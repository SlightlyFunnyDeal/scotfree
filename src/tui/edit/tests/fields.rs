//! Headless tests for the form one item is edited in: opening and
//! closing it, the tab ring, and its buttons.

use bevy_input::keyboard::Key;
use plurimus::terminal::LastCopied;

use super::{cursor, draft_plan, fixture_app, focused, is_editing, open, retype_balance};
use crate::tui::edit::Draft;
use crate::tui::edit::build::FormButton;
use crate::tui::edit::table::Row;
use crate::tui::nav::Page;
use crate::tui::support::{
    CTRL, SHIFT, character, click, composed_frame, press_key, press_key_with, show,
};

#[test]
fn enter_opens_the_row_and_esc_closes_it() {
    let mut app = fixture_app();
    show(&mut app, Page::Accounts);
    app.update();
    press_key(&mut app, Key::ArrowDown);
    let table = focused(&app);
    press_key(&mut app, Key::Enter);
    assert!(is_editing(&app));
    let frame = composed_frame(&app);
    assert!(frame.contains("5%"), "the rate as a percent: {frame}");
    assert!(
        frame.contains("[ Brokerage ▾ ]"),
        "the kind is picked: {frame}"
    );
    assert!(
        frame.contains("[ Discard ]") && frame.contains("[ Apply ]"),
        "{frame}"
    );
    assert!(
        frame.contains("╭ Accounts ") && frame.contains("│  cash "),
        "the table stays visible around the overlay: {frame}"
    );
    press_key(&mut app, Key::Escape);
    assert!(!is_editing(&app));
    assert_eq!(focused(&app), table, "focus returns to the table");
    let frame = composed_frame(&app);
    assert!(!frame.contains("[ Apply ]"), "the overlay is gone: {frame}");
}

fn focused_button(app: &bevy_app::App) -> Option<FormButton> {
    app.world().get::<FormButton>(focused(app)).copied()
}

pub(super) fn tab_to_button(app: &mut bevy_app::App, which: FormButton) {
    tab_until(app, &format!("{which:?}"), |app| {
        focused_button(app) == Some(which)
    });
}

/// Tabs on until the keyboard `is_there`, which is `named` where it never is.
pub(super) fn tab_until(
    app: &mut bevy_app::App,
    named: &str,
    is_there: impl Fn(&bevy_app::App) -> bool,
) {
    for _ in 0..TAB_LIMIT {
        if is_there(app) {
            return;
        }
        press_key(app, Key::Tab);
    }
    panic!("{named} was never reached");
}

/// More stops than any form has, so a ring that never reaches its stop
/// fails rather than spinning.
const TAB_LIMIT: usize = 40;

/// Opens the second account and types a new balance into it, leaving the
/// keyboard on the field it typed into.
pub(super) fn open_and_retype_balance(app: &mut bevy_app::App) {
    show(app, Page::Accounts);
    app.update();
    press_key(app, Key::ArrowDown);
    press_key(app, Key::Enter);
    retype_balance(app);
}

/// Tab walks from the first field to Apply and wraps back onto the first;
/// Shift-Tab from there wraps onto Apply, then Discard, then the fields;
/// whether the form is drawn alone or over its table.
#[test]
fn the_tab_ring_ends_on_discard_then_apply_wherever_it_is_drawn() {
    for (page, drawn) in [
        (Page::Household, "alone"),
        (Page::Accounts, "over its table"),
    ] {
        let mut app = fixture_app();
        open(&mut app, page);
        let first = focused(&app);
        tab_to_button(&mut app, FormButton::Apply);
        press_key(&mut app, Key::Tab);
        assert_eq!(focused(&app), first, "{drawn}: apply is the last stop");
        press_key_with(&mut app, Key::Tab, SHIFT);
        assert_eq!(
            focused_button(&app),
            Some(FormButton::Apply),
            "{drawn}: the ring wraps back onto the last widget, which applies"
        );
        press_key_with(&mut app, Key::Tab, SHIFT);
        assert_eq!(focused_button(&app), Some(FormButton::Discard), "{drawn}");
        press_key_with(&mut app, Key::Tab, SHIFT);
        assert_eq!(
            focused_button(&app),
            None,
            "{drawn}: the fields come before them"
        );
    }
}

#[test]
fn the_apply_button_stores_the_open_item() {
    let mut app = fixture_app();
    open_and_retype_balance(&mut app);
    tab_to_button(&mut app, FormButton::Apply);
    press_key(&mut app, Key::Enter);
    assert!(!is_editing(&app), "applying closes the overlay");
    assert_eq!(draft_plan(&app).accounts[1].balance, 123_456);
    assert_eq!(cursor(&mut app), Row(1), "the applied row keeps the cursor");
}

#[test]
fn the_discard_button_drops_the_open_item() {
    let mut app = fixture_app();
    open_and_retype_balance(&mut app);
    tab_to_button(&mut app, FormButton::Discard);
    press_key(&mut app, Key::Enter);
    assert!(!is_editing(&app), "discarding closes the overlay");
    assert_eq!(
        draft_plan(&app).accounts[1].balance,
        300_000,
        "the snapshot went nowhere"
    );
}

#[test]
fn shift_tab_steps_back_to_the_previous_field() {
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    let first = focused(&app);
    press_key(&mut app, Key::Tab);
    assert_ne!(focused(&app), first, "tab moved forward");
    press_key_with(&mut app, Key::Tab, SHIFT);
    assert_eq!(focused(&app), first, "shift-tab comes back");
    press_key(&mut app, Key::Escape);
}

#[test]
fn a_wheel_tick_outside_the_overlay_leaves_it_open() {
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    crate::tui::support::scroll_at(&mut app, 1, 2, 1);
    app.update();
    assert!(is_editing(&app), "a tick is not a press");
}

#[test]
fn a_press_outside_the_overlay_discards_it() {
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    let before = draft_plan(&app);
    click(&mut app, 1, 2);
    assert!(!is_editing(&app), "a press outside closes the item");
    assert_eq!(
        draft_plan(&app).accounts,
        before.accounts,
        "nothing applied"
    );
}

#[test]
fn applying_writes_the_whole_item_and_leaving_a_field_does_not() {
    let mut app = fixture_app();
    open_and_retype_balance(&mut app);
    press_key(&mut app, Key::Tab);
    assert_eq!(
        draft_plan(&app).accounts[1].balance,
        300_000,
        "leaving a field does not apply"
    );
    press_key(&mut app, Key::Enter);
    assert!(!is_editing(&app));
    assert_eq!(draft_plan(&app).accounts[1].balance, 123_456);
    assert!(app.world().resource::<Draft>().is_dirty());
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("$123,456"), "the table follows: {frame}");
    assert_eq!(cursor(&mut app), Row(1), "the applied row keeps the cursor");
}

#[test]
fn an_open_item_is_named_in_its_own_title() {
    let mut app = fixture_app();
    open(&mut app, Page::Accounts);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("Edit cash"), "the item it opened: {frame}");
    press_key(&mut app, Key::Escape);
    app.update();
    let frame = composed_frame(&app);
    assert!(
        !frame.contains("Edit cash"),
        "the closed pane names its domain again: {frame}"
    );
    press_key(&mut app, character('a'));
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("New Account"), "a new item: {frame}");
    press_key(&mut app, Key::Escape);
    open(&mut app, Page::Transfers);
    app.update();
    let frame = composed_frame(&app);
    assert!(
        !frame.contains("Edit pension-dc"),
        "a transfer is known by its id, not by the account its table leads \
         with: {frame}"
    );
    assert!(
        frame.contains("Edit dc-rollover"),
        "an unnamed item: {frame}"
    );
    press_key(&mut app, Key::Escape);
}

#[test]
fn a_field_s_text_is_selected_cut_and_pasted_back() {
    let mut app = fixture_app();
    open_and_retype_balance(&mut app);
    press_key_with(&mut app, character('a'), CTRL);
    press_key_with(&mut app, character('x'), CTRL);
    let copied = app.world().resource::<LastCopied>();
    assert_eq!(copied.0.as_deref(), Some("123456"));
    assert!(!composed_frame(&app).contains("123456"), "cut");
    press_key_with(&mut app, character('v'), CTRL);
    assert!(composed_frame(&app).contains("123456"), "pasted back");
}
