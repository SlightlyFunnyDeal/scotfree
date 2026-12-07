use crate::client::setup::examples::named;
use crate::client::table::money;
use crate::engine::params::{Inflation, TaxTables};
use crate::engine::plan::FilingStatus;
use bevy_input::keyboard::Key;

use super::Tabled;
use crate::tui::nav::Page;
use crate::tui::session::YearCursor;
use crate::tui::support::{
    Headless, SIZE, character, composed_frame, headless_app_at, picker_rows, press_key, redrawn,
    scratch_dir, show, type_text,
};

/// The example that lives in Oregon, then Washington from 2030.
fn moving_app() -> Headless {
    let (_, _, text) = named("moving-states.toml").expect("the example");
    let path = scratch_dir().join("moving.toml");
    std::fs::write(&path, text).unwrap();
    let mut app = headless_app_at(path, SIZE);
    show(&mut app, Page::TaxTables);
    app
}

fn titles(app: &bevy_app::App) -> Vec<String> {
    let tabled = app
        .world()
        .resource::<Tabled>()
        .0
        .as_ref()
        .expect("tables shown");
    tabled
        .sections
        .iter()
        .map(|section| section.title.clone())
        .collect()
}

fn picked(app: &mut bevy_app::App, key: char, query: &str) {
    press_key(app, character(key));
    type_text(app, query);
    press_key(app, Key::Enter);
}

#[test]
fn the_tables_follow_the_year_and_the_picks() {
    let mut app = moving_app();
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Income tax brackets · 2026 · Married filing jointly · Oregon"),
        "{frame}"
    );
    assert!(frame.contains("Oregon income tax"), "listed: {frame}");
    press_key(&mut app, character(']'));
    assert_eq!(
        app.world().resource::<YearCursor>().0,
        Some(2027),
        "the shared year moves"
    );
    press_key(&mut app, character('t'));
    let rows = picker_rows(&mut app);
    let own = "Where the plan lives (Oregon)";
    assert!(rows.iter().any(|(label, _)| label == own), "{rows:?}");
    type_text(&mut app, "texas");
    press_key(&mut app, Key::Enter);
    picked(&mut app, 'f', "single");
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Income tax brackets · 2027 · Single · Texas"),
        "{frame}"
    );
    assert!(frame.contains("Texas income tax"), "listed: {frame}");
    press_key(&mut app, character('t'));
    type_text(&mut app, "washington");
    redrawn(&mut app);
    assert!(
        titles(&app).contains(&"Washington brackets".to_owned()),
        "tried on"
    );
    press_key(&mut app, Key::Escape);
    let frame = redrawn(&mut app);
    assert!(frame.contains("· Single · Texas"), "put back: {frame}");
    picked(&mut app, 't', "where");
    app.world_mut().resource_mut::<YearCursor>().0 = Some(2060);
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Income tax brackets · 2060 · Single · Washington"),
        "{frame}"
    );
    assert!(composed_frame(&app).contains("] next year"));
}

#[test]
fn a_year_moved_while_away_is_shown_on_return() {
    let mut app = moving_app();
    assert!(redrawn(&mut app).contains("Income tax brackets · 2026 ·"));
    show(&mut app, Page::Ledger);
    press_key(&mut app, Key::ArrowDown);
    show(&mut app, Page::TaxTables);
    let frame = redrawn(&mut app);
    assert!(frame.contains("Income tax brackets · 2027 ·"), "{frame}");
}

#[test]
fn the_highlighted_section_is_tabled_and_kept_across_a_year() {
    let mut app = moving_app();
    press_key(&mut app, Key::ArrowDown);
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Long-term capital gains · 2026 ·"),
        "{frame}"
    );
    let params = TaxTables::embedded().params_for(2026, &Inflation::constant(0.025));
    let zero_top = money(params.ltcg.zero_until.get(FilingStatus::MarriedJoint));
    assert!(frame.contains(&zero_top), "its rows: {frame}");
    press_key(&mut app, character(']'));
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Long-term capital gains · 2027 ·"),
        "{frame}"
    );
    press_key(&mut app, Key::End);
    picked(&mut app, 't', "texas");
    let frame = redrawn(&mut app);
    assert!(frame.contains("Texas brackets · 2027 ·"), "{frame}");
    assert!(
        frame.contains("This state has no income tax."),
        "its note: {frame}"
    );
    press_key(&mut app, Key::ArrowUp);
    let frame = redrawn(&mut app);
    assert!(
        frame.contains("Taxes Social Security"),
        "rows again: {frame}"
    );
}
