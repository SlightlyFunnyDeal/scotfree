//! A tablet's soft keyboard. `bevy_ui_widgets` wants it up while a text
//! field holds the keyboard; this wants it for a picker too, and asks for
//! it again where the user put it away.

use bevy_app::{App, PreUpdate, Update};
use bevy_ecs::message::MessageReader;
use bevy_ecs::prelude::{IntoScheduleConfigs, Query, Res, Single, With};
use bevy_input::touch::{TouchInput, TouchPhase};
use bevy_input_focus::InputFocus;
use bevy_ui::{ComputedNode, UiGlobalTransform};
use bevy_window::{PrimaryWindow, Window};
use plurimus::bevy_ui_widgets::ImeSystems;

use crate::tui::picker::Picking;

pub fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        raise_for_a_picker.after(ImeSystems::ToggleWindowIMEInput),
    );
    app.add_systems(Update, ask_again.run_if(is_field_tapped));
}

/// A picker reads the keys itself, its query in no field of bevy's, which
/// has just said that none is wanted.
fn raise_for_a_picker(picking: Res<Picking>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    if picking.is_open() {
        window.ime_enabled = true;
    }
}

/// Whether a finger was lifted from what the soft keyboard types into.
fn is_field_tapped(
    mut touches: MessageReader<TouchInput>,
    focus: Res<InputFocus>,
    window: Single<&Window, With<PrimaryWindow>>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
) -> bool {
    let field = focus.get().filter(|_| window.ime_enabled);
    let field = field.and_then(|held| nodes.get(held).ok());
    let is_on_it = |touch: &TouchInput| {
        let point = touch.position * window.scale_factor();
        field.is_some_and(|(node, at)| node.contains_point(*at, point))
    };
    // Every touch is read, so one from before the field is not heard later.
    touches.read().fold(false, |is_tapped, touch| {
        is_tapped | (touch.phase == TouchPhase::Ended && is_on_it(touch))
    })
}

/// Asks Android itself: it says nothing of a keyboard put away by its own
/// button, and winit asks only where `ime_enabled` moves, which it has not.
fn ask_again() {
    #[cfg(target_os = "android")]
    if let Some(app) = bevy_android::ANDROID_APP.get() {
        app.show_soft_input(true);
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::prelude::Entity;
    use bevy_ecs::system::RunSystemOnce;
    use bevy_input::keyboard::Key;
    use bevy_math::Vec2;

    use super::*;
    use crate::tui::edit::tests::{open, tab_to_field};
    use crate::tui::nav::Page;
    use crate::tui::support::{
        Headless, ROOMY, character, headless_app_at, press_key, scratch_full_plan,
    };

    /// Stops along an account's form to its kind, a select.
    const KIND_FIELD: usize = 2;

    fn over_a_plan() -> Headless {
        let mut app = headless_app_at(scratch_full_plan(), ROOMY);
        app.add_plugins(plugin).add_message::<TouchInput>();
        app
    }

    fn is_wanted(app: &mut App) -> bool {
        app.update();
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.single(world).unwrap().ime_enabled
    }

    #[test]
    fn the_keyboard_is_wanted_for_a_text_field_and_not_for_a_select() {
        let mut app = over_a_plan();
        assert!(!is_wanted(&mut app));
        open(&mut app, Page::Accounts);
        assert!(is_wanted(&mut app), "the name");
        tab_to_field(&mut app, KIND_FIELD);
        assert!(!is_wanted(&mut app), "the kind");
    }

    #[test]
    fn the_keyboard_is_wanted_for_as_long_as_a_picker_is_open() {
        let mut app = over_a_plan();
        press_key(&mut app, character(':'));
        assert!(is_wanted(&mut app));
        press_key(&mut app, Key::Escape);
        assert!(!is_wanted(&mut app));
    }

    #[test]
    fn a_tap_on_the_field_alone_asks_for_the_keyboard_again() {
        let mut app = over_a_plan();
        open(&mut app, Page::Accounts);
        app.update();
        let world = app.world_mut();
        let held = world.resource::<InputFocus>().get().unwrap();
        let on_it = world.get::<UiGlobalTransform>(held).unwrap().translation;
        let below = on_it + Vec2::Y * world.get::<ComputedNode>(held).unwrap().size.y;
        let mut tapped = |phase, position| {
            world.write_message(TouchInput {
                phase,
                position,
                window: Entity::PLACEHOLDER,
                force: None,
                id: 0,
            });
            let is_tapped = world.run_system_once(is_field_tapped).unwrap();
            world
                .resource_mut::<bevy_ecs::message::Messages<TouchInput>>()
                .clear();
            is_tapped
        };
        assert!(tapped(TouchPhase::Ended, on_it));
        assert!(!tapped(TouchPhase::Started, on_it), "a finger still down");
        assert!(!tapped(TouchPhase::Ended, below), "the next field");
    }
}
