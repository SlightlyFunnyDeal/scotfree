//! The window planner as an Android app: where Android starts it, where
//! its files go, and what a tablet asks of the window that a desktop does
//! not - a soft keyboard for a field, and a save before Android puts the
//! app away, since it may end it there without asking.

use bevy_app::{App, Update};
use bevy_ecs::message::MessageReader;
use bevy_ecs::prelude::{Commands, DetectChanges, Query, Res, Single, With};
use bevy_input_focus::InputFocus;
use bevy_window::{AppLifecycle, PrimaryWindow, Window};
use plurimus::bevy_ui_widgets::TextInput as FieldInput;

use crate::tui::command::{self, Registry};
use crate::tui::edit::Draft;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (keyboard_for_fields, save_on_suspend));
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
/// save is, and a refusal is said as one.
fn save_on_suspend(
    mut lifecycle: MessageReader<AppLifecycle>,
    draft: Res<Draft>,
    registry: Res<Registry>,
    mut commands: Commands,
) {
    let is_suspending = lifecycle
        .read()
        .any(|state| *state == AppLifecycle::WillSuspend);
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
            // Android shows a process's own output nowhere; the log's file is
            // where a failure before the log is installed can be read.
            let log = internal.join("state");
            let _ = std::fs::create_dir_all(&log);
            let _ = std::fs::write(log.join("failed.txt"), format!("{error:#}\n"));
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
        app.world_mut().write_message(AppLifecycle::WillSuspend);
        app.update();
        let saved = store.read(Path::new(PLAN)).unwrap();
        assert!(saved.contains("name = \"renamed\""), "{saved}");
        assert!(!app.world().resource::<Draft>().is_dirty());
    }
}
