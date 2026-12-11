//! The window planner as an Android app: where Android starts it, where
//! its files go, and what a tablet asks of the window that a desktop does
//! not - keys and taps said as a desktop says them, a soft keyboard for a
//! field, and a save before Android puts the app away, since it may end it
//! there without asking.

use bevy_app::{App, First, Update};
use bevy_ecs::message::{MessageReader, MessageUpdateSystems, MessageWriter, Messages};
use bevy_ecs::prelude::{
    Commands, DetectChanges, IntoScheduleConfigs, Local, Query, Res, ResMut, Single, With,
};
use bevy_input::ButtonState;
use bevy_input::keyboard::{Key, KeyboardInput};
use bevy_input::mouse::{MouseButton, MouseButtonInput};
use bevy_input::touch::{TouchInput, TouchPhase};
use bevy_input_focus::InputFocus;
use bevy_window::{AppLifecycle, CursorMoved, PrimaryWindow, Window, WindowEvent};
use plurimus::bevy_ui_widgets::TextInput as FieldInput;

use crate::tui::command::{self, Registry};
use crate::tui::edit::Draft;

pub fn plugin(app: &mut App) {
    app.add_systems(
        First,
        (name_control_keys, touch_as_mouse).after(MessageUpdateSystems),
    );
    app.add_systems(Update, (keyboard_for_fields, save_on_suspend));
}

/// winit 0.30 names an Android key by the character Android's key map gives
/// it before its name, so Tab, Enter, Backspace and Escape arrive as control
/// characters and Space as a space; each is renamed as a desktop names it.
/// Messages cannot be changed in place, so the keys that came since the
/// last run, which nothing has read yet, are written again renamed, and the
/// rest, read in frames gone by, are dropped rather than heard twice: the
/// buffers swap only after a fixed step, not every frame.
fn name_control_keys(mut keys: ResMut<Messages<KeyboardInput>>, mut seen: Local<usize>) {
    let oldest = keys.oldest_message_count();
    let end = oldest + keys.len();
    let fresh = (*seen).max(oldest)..end;
    let needs_naming = fresh
        .clone()
        .filter_map(|id| keys.get_message(id))
        .any(|(key, _)| named(&key.logical_key).is_some());
    if needs_naming {
        let renamed: Vec<KeyboardInput> = keys
            .drain()
            .skip(fresh.start - oldest)
            .map(|mut key| {
                if let Some(named) = named(&key.logical_key) {
                    key.logical_key = named;
                }
                key
            })
            .collect();
        keys.write_batch(renamed);
    }
    *seen = keys.oldest_message_count() + keys.len();
}

fn named(key: &Key) -> Option<Key> {
    let Key::Character(text) = key else {
        return None;
    };
    Some(match text.as_str() {
        "\t" => Key::Tab,
        "\n" | "\r" => Key::Enter,
        " " => Key::Space,
        "\u{8}" => Key::Backspace,
        "\u{7f}" => Key::Delete,
        "\u{1b}" => Key::Escape,
        _ => return None,
    })
}

/// A tap is the mouse's press where the finger is, as a browser makes it:
/// plurimus reads the mouse alone. Only the first finger down counts.
fn touch_as_mouse(
    mut touches: MessageReader<TouchInput>,
    mut finger: Local<Option<u64>>,
    mut moved: MessageWriter<CursorMoved>,
    mut buttons: MessageWriter<MouseButtonInput>,
    mut events: MessageWriter<WindowEvent>,
) {
    for touch in touches.read() {
        if finger.is_some_and(|id| id != touch.id) {
            continue;
        }
        let cursor = CursorMoved {
            window: touch.window,
            position: touch.position,
            delta: None,
        };
        moved.write(cursor.clone());
        events.write(WindowEvent::CursorMoved(cursor));
        let state = match touch.phase {
            TouchPhase::Started => {
                *finger = Some(touch.id);
                ButtonState::Pressed
            }
            TouchPhase::Moved => continue,
            TouchPhase::Ended | TouchPhase::Canceled => {
                *finger = None;
                ButtonState::Released
            }
        };
        let press = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window: touch.window,
        };
        buttons.write(press);
        events.write(WindowEvent::MouseButtonInput(press));
    }
}

/// The soft keyboard is up while a text field holds the keyboard, and
/// down otherwise; bevy asks winit, which asks Android.
fn keyboard_for_fields(
    focus: Res<InputFocus>,
    fields: Query<(), With<FieldInput>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    if !focus.is_changed() {
        return;
    }
    let is_wanted = focus.get().is_some_and(|entity| fields.contains(entity));
    if window.ime_enabled != is_wanted {
        window.ime_enabled = is_wanted;
    }
}

/// Unsaved edits are saved in the frame Android gives before suspending,
/// through the `save` command, so they are validated and written as any
/// save is, and a refusal is said as one. `bevy_winit` 0.20 says that frame
/// `Suspended` on Android, having moved past `WillSuspend` before it tells.
fn save_on_suspend(
    mut lifecycle: MessageReader<AppLifecycle>,
    draft: Res<Draft>,
    registry: Res<Registry>,
    mut commands: Commands,
) {
    let is_suspending = lifecycle
        .read()
        .any(|state| matches!(state, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    if is_suspending
        && draft.is_dirty()
        && let Some(save) = command::named(command::SAVE)
    {
        registry.run(&mut commands, save);
    }
}

#[cfg(target_os = "android")]
mod entry {
    use std::path::{Path, PathBuf};

    use bevy_android::android_activity::AndroidApp;

    use super::super::{DesktopArgs, run};
    use crate::client::environment::state_dir;
    use crate::tui::TuiArgs;

    /// Where android-activity starts the app, on a thread of its own.
    #[expect(
        clippy::no_mangle_with_rust_abi,
        reason = "android-activity declares it `extern \"Rust\"`"
    )]
    #[unsafe(no_mangle)]
    pub fn android_main(app: AndroidApp) {
        let internal = app.internal_data_path().unwrap_or_default();
        let external = app.external_data_path().unwrap_or_else(|| internal.clone());
        // SAFETY: the first thing the app does, before any thread it starts
        // could read the environment.
        unsafe { set_folders(&internal, &external) };
        let plans = external.join("plans");
        let _ = std::fs::create_dir_all(&plans);
        bevy_android::ANDROID_APP.get_or_init(|| app);
        let args = DesktopArgs {
            tui: TuiArgs {
                path: plans,
                tax_dir: Vec::new(),
            },
            light: false,
        };
        if let Err(error) = run(&args) {
            // Android shows a process's own output nowhere; beside the log is
            // where a failure before the log is installed can be read.
            let state = state_dir().unwrap_or_else(|_| internal.join("state"));
            let _ = std::fs::create_dir_all(&state);
            let _ = std::fs::write(state.join("failed.txt"), format!("{error:#}\n"));
        }
    }

    /// The XDG folders the planner finds its own in: config beside the plans,
    /// where a computer reaches over USB, and state inside the app.
    ///
    /// # Safety
    ///
    /// As [`std::env::set_var`]: no other thread reads the environment.
    unsafe fn set_folders(internal: &Path, external: &Path) {
        let folders: [(&str, PathBuf); 4] = [
            ("HOME", external.to_path_buf()),
            ("XDG_CONFIG_HOME", external.join("config")),
            ("XDG_STATE_HOME", internal.join("state")),
            ("XDG_CACHE_HOME", internal.join("cache")),
        ];
        for (name, folder) in folders {
            unsafe { std::env::set_var(name, folder) };
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use bevy_ecs::prelude::Entity;
    use bevy_ecs::system::RunSystemOnce;

    use super::*;
    use crate::tui::store::Store;
    use crate::tui::store::memory::MemoryStore;
    use crate::tui::support::{SIZE, TEST_PLAN, commit_edit, headless_app_over};

    const PLAN: &str = "/workspace/plan.toml";

    fn ime_of(app: &mut App) -> bool {
        let world = app.world_mut();
        world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .single(world)
            .unwrap()
            .ime_enabled
    }

    fn focus(app: &mut App, entity: Option<Entity>) {
        app.world_mut()
            .insert_resource(entity.map(InputFocus::from_entity).unwrap_or_default());
        app.world_mut()
            .run_system_once(keyboard_for_fields)
            .unwrap();
    }

    fn over_a_plan() -> (crate::tui::support::Headless, Arc<dyn Store>) {
        let store: Arc<dyn Store> = Arc::new(MemoryStore::default());
        store.create_dir_all(Path::new("/workspace")).unwrap();
        store.write(Path::new(PLAN), TEST_PLAN).unwrap();
        let app = headless_app_over(Arc::clone(&store), PathBuf::from(PLAN), SIZE);
        (app, store)
    }

    fn key(logical_key: Key) -> KeyboardInput {
        KeyboardInput {
            key_code: bevy_input::keyboard::KeyCode::Tab,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    fn read<M: bevy_ecs::message::Message + Clone>(app: &App) -> Vec<M> {
        let messages = app.world().resource::<Messages<M>>();
        messages.get_cursor().read(messages).cloned().collect()
    }

    /// Every key a reader running each frame hears, in order.
    #[derive(bevy_ecs::prelude::Resource, Default)]
    struct Heard(Vec<Key>);

    fn hear(mut keys: MessageReader<KeyboardInput>, mut heard: ResMut<Heard>) {
        heard
            .0
            .extend(keys.read().map(|key| key.logical_key.clone()));
    }

    #[test]
    fn control_characters_are_named_keys_and_each_is_heard_once() {
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .init_resource::<Heard>()
            .add_systems(First, name_control_keys.after(MessageUpdateSystems))
            .add_systems(Update, hear);
        // As under bevy_time, whose buffers swap only after a fixed step.
        app.world_mut()
            .resource_mut::<bevy_ecs::message::MessageRegistry>()
            .should_update = bevy_ecs::message::ShouldUpdateMessages::Waiting;
        for frame in [&["\t", "a"][..], &["\n"], &[], &["b"]] {
            for text in frame {
                app.world_mut()
                    .write_message(key(Key::Character((*text).into())));
            }
            app.update();
        }
        let heard = &app.world().resource::<Heard>().0;
        let a = Key::Character("a".into());
        let b = Key::Character("b".into());
        assert_eq!(heard, &[Key::Tab, a, Key::Enter, b]);
    }

    #[test]
    fn a_tap_is_the_mouse_pressed_and_released_where_the_finger_is() {
        let mut app = App::new();
        app.add_message::<TouchInput>()
            .add_message::<CursorMoved>()
            .add_message::<MouseButtonInput>()
            .add_message::<WindowEvent>()
            .add_systems(First, touch_as_mouse);
        let at = bevy_math::Vec2::new(10.0, 20.0);
        for (phase, id) in [
            (TouchPhase::Started, 1),
            (TouchPhase::Started, 2),
            (TouchPhase::Ended, 1),
        ] {
            app.world_mut().write_message(TouchInput {
                phase,
                position: at,
                window: Entity::PLACEHOLDER,
                force: None,
                id,
            });
        }
        app.update();
        let states: Vec<ButtonState> = read::<MouseButtonInput>(&app)
            .into_iter()
            .map(|press| press.state)
            .collect();
        assert_eq!(states, [ButtonState::Pressed, ButtonState::Released]);
        let moved = read::<CursorMoved>(&app);
        assert!(
            moved.iter().all(|cursor| cursor.position == at),
            "{moved:?}"
        );
        assert_eq!(read::<WindowEvent>(&app).len(), 4);
    }

    #[test]
    fn the_soft_keyboard_is_up_while_a_text_field_holds_the_keyboard() {
        let (mut app, _) = over_a_plan();
        let field = app.world_mut().spawn(FieldInput).id();
        let other = app.world_mut().spawn_empty().id();
        focus(&mut app, Some(field));
        assert!(ime_of(&mut app));
        focus(&mut app, Some(other));
        assert!(!ime_of(&mut app));
        focus(&mut app, Some(field));
        focus(&mut app, None);
        assert!(!ime_of(&mut app));
    }

    #[test]
    fn unsaved_edits_are_saved_as_android_suspends_and_nothing_else_is() {
        let (mut app, store) = over_a_plan();
        app.add_message::<AppLifecycle>().add_plugins(plugin);
        app.world_mut().write_message(AppLifecycle::WillSuspend);
        app.update();
        assert_eq!(store.read(Path::new(PLAN)).unwrap(), TEST_PLAN);
        commit_edit(&mut app, |plan| plan.plan.name = Some("renamed".to_owned()));
        app.world_mut().write_message(AppLifecycle::Running);
        app.update();
        assert!(app.world().resource::<Draft>().is_dirty());
        app.world_mut().write_message(AppLifecycle::Suspended);
        app.update();
        let saved = store.read(Path::new(PLAN)).unwrap();
        assert!(saved.contains("name = \"renamed\""), "{saved}");
        assert!(!app.world().resource::<Draft>().is_dirty());
    }
}
