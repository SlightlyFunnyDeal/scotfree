//! Driving a headless app as a user would: keys, the pointer, commands
//! and the clock, over plurimus's own injection.

use std::time::Duration;

use bevy_app::App;
use bevy_ecs::prelude::Entity;
use bevy_input::keyboard::Key;
use bevy_math::Vec2;
use bevy_time::TimeUpdateStrategy;
use bevy_window::{Window, WindowRef};
use plurimus::bevy_camera::NormalizedRenderTarget;
use plurimus::bevy_picking::backend::HitData;
use plurimus::bevy_picking::events::{Pointer, PointerClick};
use plurimus::bevy_picking::pointer::{Location, PointerButton, PointerId};
use plurimus::input::KeyModifiers;
pub use plurimus::testing::{character, click, move_to, press_key, press_key_with, scroll_at};
use plurimus::testing::{press_at, release_at, write_press_at};

use crate::tui::command::Registry;

pub const CTRL: KeyModifiers = KeyModifiers::none().with_ctrl(true);
pub const ALT: KeyModifiers = KeyModifiers::none().with_alt(true);
/// Shift, which is how the terminal layer delivers back-tab.
pub const SHIFT: KeyModifiers = KeyModifiers::none().with_shift(true);

/// Runs the command named `name` through the registry, for where no key
/// reaches it: an open item keeps the plain keys, and the palette with
/// them.
pub fn invoke(app: &mut App, name: &str) {
    let command =
        crate::tui::command::named(name).unwrap_or_else(|| panic!("no command named {name}"));
    app.world_mut().resource_scope(
        |world, registry: bevy_ecs::change_detection::Mut<Registry>| {
            registry.run(&mut world.commands(), command);
        },
    );
    app.update();
}

/// Runs the command named `name` from the palette.
pub fn run_command(app: &mut App, name: &str) {
    press_key(app, character(':'));
    type_text(app, name);
    press_key(app, Key::Enter);
    app.update();
}

/// A click of the window's pointer on `entity`, at `position` in pixels.
/// The event climbs to the root and then to the pointer's window, which
/// has to be one, or it climbs from there again.
pub fn click_entity(app: &mut App, entity: Entity, position: Vec2) {
    let window = app.world_mut().spawn(Window::default()).id();
    let target = WindowRef::Primary.normalize(Some(window)).unwrap();
    let location = Location {
        target: NormalizedRenderTarget::Window(target),
        position,
    };
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: Pointer::new(PointerId::Mouse, location),
        button: PointerButton::Primary,
        hit: HitData::new(entity, 0.0, None, None),
        duration: Duration::ZERO,
        count: 1,
    });
}

/// A press at `from`, the pointer moved a row at a time down to `rows`
/// below it, and its release there.
pub fn drag_down(app: &mut App, from: (u16, u16), rows: u16) {
    let (column, row) = from;
    press_at(app, column, row);
    for below in 1..=rows {
        move_to(app, column, row + below);
    }
    release_at(app, column, row + rows);
}

/// A press and its release in one frame, as a tap sends them.
pub fn tap(app: &mut App, column: u16, row: u16) {
    write_press_at(app, column, row);
    release_at(app, column, row);
}

/// Lets `by` pass in one frame, then ticks once more at the clock's own
/// pace so what that frame moved is drawn.
pub fn let_pass(app: &mut App, by: Duration) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(by));
    app.update();
    app.insert_resource(TimeUpdateStrategy::Automatic);
    app.update();
}

/// Writes `text` over `path` a moment after its last write, so its mtime
/// moves, and lets the watch's beat come round.
pub fn change_on_disk(app: &mut App, path: &std::path::Path, text: &str) {
    std::thread::sleep(Duration::from_millis(50));
    std::fs::write(path, text).unwrap();
    let_pass(
        app,
        Duration::from_secs_f32(crate::tui::watch::POLL_SECONDS),
    );
}

/// Types `text` one key press per character.
pub fn type_text(app: &mut App, text: &str) {
    for typed in text.chars() {
        press_key(app, character(typed));
    }
}
