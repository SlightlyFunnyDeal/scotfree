//! Headless tests for a form's height and scrolling: it stands as tall as
//! its rows on show, and what the body cannot hold scrolls.

use bevy_app::App;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::prelude::{Entity, With};
use bevy_input::keyboard::Key;
use bevy_ui::ScrollPosition;
use bevy_ui::UiGlobalTransform;
use plurimus::bevy_camera::visibility::InheritedVisibility;
use plurimus::bevy_ui_widgets::Scrollbar;

use super::{INVESTED, fixture_app, form_box, open, shows_row, tab_to_field, tab_to_key};
use crate::tui::edit::build::FormFields;
use crate::tui::nav::Page;
use crate::tui::support::{
    cell_of, cell_style, composed_frame, grounded, press_key, scroll_at, show, worn,
};

/// The rows the open form's box takes, its frame included.
fn form_rows(frame: &str) -> usize {
    let (top, left) = form_box(frame);
    let mut below = frame.lines().skip(top);
    let bottom = below.position(|line| line.chars().nth(left) == Some('╰'));
    bottom.unwrap_or_else(|| panic!("no foot: {frame}")) + 1
}

/// Where the open form's thumb stands down its bar, while the bar is shown.
fn thumb(app: &mut App) -> Option<f32> {
    let world = app.world_mut();
    let bars: Vec<(Entity, Entity)> = world
        .query::<(Entity, &Scrollbar)>()
        .iter(world)
        .map(|(bar, scrollbar)| (bar, scrollbar.target))
        .collect();
    let (bar, _) = bars
        .into_iter()
        .find(|&(_, target)| world.get::<FormFields>(target).is_some())?;
    let thumb = world.get::<Children>(bar)?.first().copied()?;
    let is_shown = world.get::<InheritedVisibility>(thumb)?.get();
    is_shown.then(|| {
        world
            .get::<UiGlobalTransform>(thumb)
            .map(|at| at.translation.y)
    })?
}

#[test]
fn a_form_stands_as_tall_as_its_rows_on_show() {
    let mut app = fixture_app();
    show(&mut app, Page::Accounts);
    app.update();
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::Enter);
    let fixed = form_rows(&composed_frame(&app));
    // ID, name, type, owner, balance, basis, invested, return, locked,
    // drain; help and foot; the frame.
    assert_eq!(fixed, 10 + 6 + 2);
    tab_to_field(&mut app, INVESTED);
    press_key(&mut app, Key::ArrowRight);
    app.update();
    let mixed = form_rows(&composed_frame(&app));
    assert_eq!(
        mixed,
        fixed + 2,
        "a return gives way to stocks, bonds and cash"
    );
}

/// What the Market form holds first and last, which the body cannot
/// hold together at the least terminal the shell takes.
const FIRST: &str = "Leave at least";
const LAST: &str = "Wrap";

#[test]
fn a_tick_over_a_field_scrolls_the_form_a_row() {
    let mut app = fixture_app();
    open(&mut app, Page::Market);
    app.update();
    let (column, row) = cell_of(&app, FIRST);
    scroll_at(&mut app, column, row, 1);
    app.update();
    let mut columns = app
        .world_mut()
        .query_filtered::<&ScrollPosition, With<FormFields>>();
    let scrolled = columns.single(app.world()).expect("one field column");
    assert_eq!(scrolled.0, bevy_math::Vec2::new(0.0, 1.0));
}

#[test]
fn a_form_taller_than_the_body_scrolls_to_the_field_holding_the_keyboard() {
    let mut app = fixture_app();
    open(&mut app, Page::Market);
    app.update();
    let frame = composed_frame(&app);
    assert!(
        shows_row(&frame, FIRST) && !shows_row(&frame, LAST),
        "{frame}"
    );
    let at_top = thumb(&mut app).expect("a bar");
    tab_to_key(&mut app, "wraps");
    app.update();
    let frame = composed_frame(&app);
    assert!(
        shows_row(&frame, LAST) && !shows_row(&frame, FIRST),
        "{frame}"
    );
    assert!(
        thumb(&mut app).expect("a bar") > at_top,
        "the thumb follows"
    );
    assert!(frame.contains("[ Apply ]"), "the foot stays: {frame}");
    tab_to_key(&mut app, "leave_at_least");
    app.update();
    let frame = composed_frame(&app);
    assert!(shows_row(&frame, FIRST), "back up: {frame}");
}

#[test]
fn a_bar_is_drawn_only_while_the_fields_overflow() {
    let mut app = fixture_app();
    open(&mut app, Page::Market);
    app.update();
    assert!(thumb(&mut app).is_some(), "the Market's fields overflow");
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    app.update();
    assert_eq!(thumb(&mut app), None, "an account's fields fit");
}

#[test]
fn the_bar_paints_a_dim_thumb_on_a_striped_track_in_the_terminal() {
    let mut app = fixture_app();
    open(&mut app, Page::Market);
    app.update();
    let theme = worn(&app).clone();
    let stripe = theme.stripe.expect("the test theme names a stripe");
    let dim = grounded(&app, theme.dim);
    // The form stands left of the page's own list, whose bar is painted too.
    let column = dim
        .iter()
        .map(|&(column, _)| column)
        .min()
        .expect("a thumb");
    let thumb: Vec<u16> = dim
        .into_iter()
        .filter(|&(at, _)| at == column)
        .map(|(_, row)| row)
        .collect();
    let bottom = *thumb.last().unwrap();
    assert!(
        thumb.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "{thumb:?}"
    );
    assert_eq!(
        cell_style(&app, column, bottom + 1).bg,
        Some(stripe),
        "the track below the thumb"
    );
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    app.update();
    assert!(
        grounded(&app, theme.dim).is_empty(),
        "no thumb while it fits"
    );
}
