//! Headless tests for a residency's places, picked through the search a
//! set too long for a menu opens.

use bevy_input::keyboard::Key;

use super::fields::tab_to_button;
use super::{draft_plan, fixture_app_sized, open, tab_to_key};
use crate::engine::plan::IncomeKind;
use crate::tui::edit::build::FormButton;
use crate::tui::nav::Page;
use crate::tui::support::{SIZE, character, commit_edit, composed_frame, press_key, type_text};

#[test]
fn a_place_is_searched_for_and_applied() {
    let mut app = fixture_app_sized(SIZE);
    open(&mut app, Page::Residency);
    press_key(&mut app, character(' '));
    type_text(&mut app, "portu");
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("Portugal"), "{frame}");
    assert!(!frame.contains("Poland"), "what matches: {frame}");
    press_key(&mut app, Key::Enter);

    press_key(&mut app, Key::Tab);
    press_key(&mut app, character(' '));
    type_text(&mut app, "none");
    press_key(&mut app, Key::Enter);

    tab_to_button(&mut app, FormButton::Apply);
    press_key(&mut app, Key::Enter);
    let residency = draft_plan(&app).residency.remove(0);
    assert_eq!(residency.country, "pt");
    assert_eq!(residency.state, None, "a field that may be empty");
    assert_eq!(draft_plan(&app).validate(), []);
}

#[test]
fn a_pension_s_untaxed_state_is_searched_for_too() {
    let mut app = fixture_app_sized(SIZE);
    commit_edit(&mut app, |plan| {
        plan.income[0].kind = IncomeKind::Pension;
        plan.income[0].pretax = None;
        plan.income[0].covered = false;
    });
    open(&mut app, Page::Income);
    tab_to_key(&mut app, "state_exempt");
    press_key(&mut app, character(' '));
    type_text(&mut app, "new y");
    press_key(&mut app, Key::Enter);
    tab_to_button(&mut app, FormButton::Apply);
    press_key(&mut app, Key::Enter);
    assert_eq!(draft_plan(&app).income[0].state_exempt, ["ny"]);
}
