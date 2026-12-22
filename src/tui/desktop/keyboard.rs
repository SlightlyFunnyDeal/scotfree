//! A tablet's soft keyboard. `bevy_ui_widgets` wants it up while a text
//! field holds the keyboard; this wants it for a picker too, asks for it
//! again where the user put it away, and lifts the frame clear of it.

use bevy_app::{App, PostUpdate, PreUpdate, Update};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::message::{MessageReader, MessageWriter};
use bevy_ecs::prelude::{IntoScheduleConfigs, Query, Res, Resource, Single, With};
use bevy_input::touch::{TouchInput, TouchPhase};
use bevy_input_focus::InputFocus;
use bevy_ui::{ComputedNode, UiGlobalTransform, UiTransform, Val, Val2};
use bevy_window::{PrimaryWindow, RequestRedraw, Window};
use plurimus::bevy_ui_widgets::ImeSystems;

use crate::tui::layout::{Placed, Root};
use crate::tui::overlay::Centred;
use crate::tui::picker::Picking;

/// Where the part of the screen in view ends, down from its top in
/// physical pixels: the soft keyboard's top edge while it is up. Nothing
/// until Android has said.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
struct InView(Option<f32>);

pub fn plugin(app: &mut App) {
    app.init_resource::<InView>();
    app.add_systems(
        PreUpdate,
        raise_for_a_picker.after(ImeSystems::ToggleWindowIMEInput),
    );
    app.add_systems(Update, ask_again.run_if(is_field_tapped));
    #[cfg(target_os = "android")]
    app.add_systems(Update, see_what_is_in_view);
    app.add_systems(PostUpdate, lift_the_frame.after(Placed));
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

/// Asked every frame, winit dropping Android's word that it moved: an idle
/// window may be a beat late to see it.
#[cfg(target_os = "android")]
fn see_what_is_in_view(mut in_view: bevy_ecs::prelude::ResMut<InView>) {
    use bevy_ecs::change_detection::DetectChangesMut as _;

    let bottom = bevy_android::ANDROID_APP
        .get()
        .map(|app| app.content_rect().bottom as f32);
    in_view.set_if_neq(InView(bottom));
}

/// A node's top and bottom edges.
type Edges = (f32, f32);

fn edges((node, at): (&ComputedNode, &UiGlobalTransform)) -> Edges {
    let half = node.size.y / 2.0;
    (at.translation.y - half, at.translation.y + half)
}

/// Lifts the whole frame while the soft keyboard is wanted, so what holds
/// the keyboard, and as much as fits of the box it stands in, are in view.
/// The lift shows on the next frame, which is asked for.
fn lift_the_frame(
    (in_view, focus, window): (
        Res<InView>,
        Res<InputFocus>,
        Single<&Window, With<PrimaryWindow>>,
    ),
    nodes: Query<(&ComputedNode, &UiGlobalTransform)>,
    (parents, boxes): (Query<&ChildOf>, Query<(), With<Centred>>),
    root: Single<(&ComputedNode, &UiGlobalTransform, &mut UiTransform), With<Root>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (node, at, mut transform) = root.into_inner();
    let row = node.rem_size.0 / node.inverse_scale_factor;
    // Read against the frame's own top, a place is the same however far the
    // frame is lifted already.
    let (frame_top, _) = edges((node, at));
    let rows = |entity| {
        let (top, bottom) = edges(nodes.get(entity).ok()?);
        Some(rows_up(
            (top - frame_top, bottom - frame_top),
            in_view.0?,
            row,
        ))
    };
    let held = focus.get().filter(|_| window.ime_enabled);
    let lift = held.map_or(0.0, |held| {
        let standing = std::iter::once(held)
            .chain(parents.iter_ancestors(held))
            .find(|&above| boxes.contains(above));
        let lifts = [Some(held), standing]
            .into_iter()
            .flatten()
            .filter_map(rows);
        lifts.fold(0.0, f32::max)
    });
    let lifted = Val2::new(Val::ZERO, Val::Rem(-lift));
    if transform.translation != lifted {
        transform.translation = lifted;
        redraw.write(RequestRedraw);
    }
}

/// The whole rows, each `row` tall, that bring `bottom` above `in_view`
/// without taking `top` off the screen; none where it is there already.
fn rows_up((top, bottom): Edges, in_view: f32, row: f32) -> f32 {
    let under = ((bottom - in_view) / row).ceil();
    under.min((top / row).round()).max(0.0)
}

#[cfg(test)]
mod tests {
    use bevy_ecs::message::Messages;
    use bevy_ecs::prelude::{Component, Entity};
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
            world.resource_mut::<Messages<TouchInput>>().clear();
            is_tapped
        };
        assert!(tapped(TouchPhase::Ended, on_it));
        assert!(!tapped(TouchPhase::Started, on_it), "a finger still down");
        assert!(!tapped(TouchPhase::Ended, below), "the next field");
    }

    /// Stops along an account's form to its balance, a text field.
    const BALANCE_FIELD: usize = 4;

    /// Shows the rows above `in_view` alone, and lets the frame settle.
    fn view(app: &mut App, in_view: u16) {
        app.insert_resource(InView(Some(f32::from(in_view))));
        app.update();
        app.update();
    }

    /// Where the one `Marked` node is on screen, a pixel a row.
    fn place_of<Marked: Component>(app: &mut App) -> Edges {
        let world = app.world_mut();
        let mut nodes = world.query_filtered::<(&ComputedNode, &UiGlobalTransform), With<Marked>>();
        edges(nodes.single(world).unwrap())
    }

    fn place_of_the_held(app: &App) -> Edges {
        let world = app.world();
        let held = world.resource::<InputFocus>().get().unwrap();
        let node = world.get::<ComputedNode>(held).unwrap();
        edges((node, world.get::<UiGlobalTransform>(held).unwrap()))
    }

    #[test]
    fn a_picker_is_lifted_onto_the_keyboard_and_put_back_as_it_goes() {
        let mut app = over_a_plan();
        press_key(&mut app, character(':'));
        view(&mut app, ROOMY.rows);
        let (_, bottom) = place_of::<Centred>(&mut app);
        assert_eq!(place_of::<Root>(&mut app).0, 0.0, "in view already");
        view(&mut app, bottom as u16 - 5);
        assert_eq!(place_of::<Centred>(&mut app).1, bottom - 5.0);
        app.update();
        let still = place_of::<Centred>(&mut app).1;
        assert_eq!(still, bottom - 5.0, "lifted once, not every frame");
        press_key(&mut app, Key::Escape);
        app.update();
        app.update();
        assert_eq!(place_of::<Root>(&mut app).0, 0.0);
    }

    #[test]
    fn a_form_taller_than_the_room_left_keeps_the_field_typed_in_in_view() {
        let mut app = over_a_plan();
        open(&mut app, Page::Accounts);
        view(&mut app, 12);
        let (top, bottom) = place_of::<Centred>(&mut app);
        assert!(top == 0.0 && bottom > 12.0, "as much as fits: {top}");
        tab_to_field(&mut app, KIND_FIELD);
        view(&mut app, 12);
        assert_eq!(place_of::<Root>(&mut app).0, 0.0, "a select types nothing");
        tab_to_field(&mut app, BALANCE_FIELD - KIND_FIELD);
        view(&mut app, 4);
        assert_eq!(place_of_the_held(&app).1, 4.0, "the balance");
    }

    #[test]
    fn a_lift_is_whole_rows_and_never_takes_the_top_off_the_screen() {
        assert_eq!(rows_up((100.0, 400.0), 400.0, 40.0), 0.0);
        assert_eq!(rows_up((200.0, 401.0), 400.0, 40.0), 1.0);
        assert_eq!(rows_up((80.0, 900.0), 400.0, 40.0), 2.0);
    }
}
