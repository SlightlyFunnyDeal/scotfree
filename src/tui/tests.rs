//! Headless shell behavior tests.

use std::collections::BTreeSet;
use std::time::Duration;

use bevy_app::App;
use bevy_input::keyboard::Key;
use bevy_ui::{Display, Node};
use plurimus::terminal::TerminalSize;

use crate::engine::plan::Plan;
use bevy_input_focus::InputFocus;

use super::command;
use super::edit::Draft;
use super::layout;
use super::nav::surface::SurfaceRoot;
use super::nav::{self, Page};
use super::picker_tests::is_palette_open;
use super::session::{NO_DOCUMENT, Projected, Session, YearCursor};
use super::support::{
    self, CTRL, ROOMY, SIZE, active_page as active, change_on_disk, character, commit_edit,
    composed_frame, headless_app, headless_app_at, is_browsing, let_pass, press_key,
    press_key_with, said, show,
};

/// The pages whose root takes room in the body.
fn shown_pages(app: &mut App) -> BTreeSet<Page> {
    let world = app.world_mut();
    let mut roots = world.query::<(&SurfaceRoot, &Node)>();
    roots
        .iter(world)
        .filter(|(_, node)| node.display != Display::None)
        .filter_map(|(root, _)| root.0)
        .collect()
}

fn plan_name(app: &App) -> String {
    let projected = app.world().resource::<Projected>();
    projected.plan.plan.name.clone().unwrap_or_default()
}

/// Whether what holds the keyboard is a form, or sits in one.
fn is_in_a_form(app: &mut App) -> bool {
    let mut at = app.world().resource::<InputFocus>().get();
    let mut lineage = app.world_mut().query::<&bevy_ecs::hierarchy::ChildOf>();
    while let Some(entity) = at {
        if app.world().get::<super::edit::EditForm>(entity).is_some() {
            return true;
        }
        at = lineage
            .get(app.world(), entity)
            .ok()
            .map(bevy_ecs::hierarchy::ChildOf::parent);
    }
    false
}

#[test]
fn a_directory_launches_the_shell_empty() {
    let plan = support::scratch_plan();
    let mut app = headless_app_at(plan.parent().unwrap().to_path_buf(), SIZE);
    assert!(is_browsing(&app), "asking which file to open");
    press_key(&mut app, Key::Escape);
    let frame = composed_frame(&app);
    assert!(frame.contains("no document"), "{frame}");
    assert!(!frame.contains("Income / Taxes"), "{frame}");
    assert!(
        frame.contains("New plan") && frame.contains("Start from"),
        "and offers to build one: {frame}"
    );
    assert!(shown_pages(&mut app).is_empty(), "no page of a plan");
    assert!(
        app.world().resource::<InputFocus>().get().is_some(),
        "the new plan's form takes the keyboard"
    );
    assert_eq!(
        support::lit_tab(&mut app),
        Some(nav::Group::Plan.tab()),
        "the one tab with anything to say"
    );
    let before = active(&app);
    support::invoke(&mut app, "tab-next");
    assert_eq!(active(&app), before, "and the others refuse to be shown");
    assert_eq!(said(&app).last().map(String::as_str), Some(NO_DOCUMENT));
    show(&mut app, Page::Accounts);
    assert!(
        shown_pages(&mut app).is_empty(),
        "a page shown draws nothing"
    );
    assert!(
        is_in_a_form(&mut app),
        "and its table takes no keyboard from the form"
    );
    let frame = composed_frame(&app);
    assert!(!frame.contains("save"), "no hint for what refuses: {frame}");
    support::run_command(&mut app, "save");
    assert_eq!(
        said(&app).last().map(String::as_str),
        Some(NO_DOCUMENT),
        "saving is refused rather than run"
    );
    press_key(&mut app, character(':'));
    assert!(is_palette_open(&app), "the palette still opens");
}

#[test]
fn every_command_that_needs_a_document_refuses_without_one() {
    let mut app = headless_app_at(support::scratch_dir(), SIZE);
    let setup = None;
    let refused: Vec<_> = command::all()
        .filter(|command| !command.spec().scope.covers(setup))
        .collect();
    for &command in &refused {
        support::invoke(&mut app, command.spec().name);
        assert_eq!(
            said(&app).last().map(String::as_str),
            Some(NO_DOCUMENT),
            "{}",
            command.spec().name
        );
    }
    let refusals = said(&app)
        .iter()
        .filter(|line| *line == NO_DOCUMENT)
        .count();
    assert_eq!(refusals, refused.len());
}

#[test]
fn tab_keys_step_through_every_tab_and_wrap() {
    let mut app = headless_app(SIZE);
    press_key_with(&mut app, Key::ArrowDown, CTRL);
    assert_eq!(active(&app), Page::Ledger);
    assert_eq!(shown_pages(&mut app), BTreeSet::from([Page::Ledger]));
    for _ in 1..nav::TAB_COUNT {
        press_key_with(&mut app, Key::ArrowDown, CTRL);
    }
    assert_eq!(active(&app), Page::Overview, "the last tab wraps");
    press_key_with(&mut app, Key::ArrowUp, CTRL);
    assert_eq!(active(&app), Page::Accounts, "and backwards, to the plan");
    assert!(frame_of(&mut app).contains("Conversions"));
}

fn frame_of(app: &mut App) -> String {
    app.update();
    composed_frame(app)
}

#[test]
fn q_exits() {
    let mut app = headless_app(SIZE);
    press_key(&mut app, character('q'));
    assert!(app.should_exit().is_some());
}

#[test]
fn small_terminals_get_only_the_notice() {
    let mut app = headless_app(TerminalSize::new(40, 10));
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("terminal too small"), "{frame}");
    assert!(!frame.contains("q quit"), "{frame}");
    assert!(!frame.contains("Income / Taxes"), "{frame}");
}

fn resize(app: &mut App, size: TerminalSize) {
    app.insert_resource(size);
    app.update();
    app.update();
}

#[test]
fn the_chrome_keeps_the_first_and_last_rows_through_a_resize() {
    let mut app = headless_app(SIZE);
    app.update();
    for size in [SIZE, TerminalSize::new(160, 40)] {
        resize(&mut app, size);
        let frame = composed_frame(&app);
        let rows: Vec<&str> = frame.lines().collect();
        assert_eq!(rows.len(), usize::from(size.rows));
        assert!(rows[0].contains('\u{256d}'), "the tab row: {frame}");
        assert!(rows[rows.len() - 1].contains("q quit"), "{frame}");
        assert!(
            rows[usize::from(layout::BODY_TOP)].contains("Lowest after retiring"),
            "the body starts under the tab row: {frame}"
        );
    }
    resize(&mut app, TerminalSize::new(40, 10));
    assert!(!composed_frame(&app).contains("q quit"));
    resize(&mut app, SIZE);
    let frame = composed_frame(&app);
    assert!(frame.lines().last().unwrap().contains("q quit"), "{frame}");
    assert!(!frame.contains("terminal too small"), "{frame}");
}

#[test]
fn the_ledger_tables_years_over_the_cursor_year_in_full() {
    let mut app = headless_app(ROOMY);
    show(&mut app, Page::Ledger);
    app.update();
    let frame = composed_frame(&app);
    assert!(
        frame.contains("╭ Ledger · today's dollars · Balances by treatment "),
        "{frame}"
    );
    assert!(frame.contains("Net worth"), "{frame}");
    assert!(
        frame.contains("╭ To do in 2026 ") && frame.contains("╭ So far · today's dollars "),
        "the panes name the cursor year and their dollars: {frame}"
    );
    assert!(frame.contains("salary"), "{frame}");
    assert!(frame.contains("Spending"), "{frame}");
    assert!(
        !frame.contains("Unfunded"),
        "nothing unfunded, so no line for it: {frame}"
    );
    let surplus = app.world().resource::<Projected>().projection.years[0].surplus;
    let saved = format!("+{} surplus", crate::client::present::money(surplus));
    assert!(frame.contains(&saved), "{frame}");
    press_key(&mut app, Key::ArrowDown);
    app.update();
    assert_eq!(
        app.world().resource::<YearCursor>().0,
        Some(2027),
        "arrow moves the cursor off the first year"
    );
    let frame = composed_frame(&app);
    assert!(frame.contains("╭ To do in 2027 "), "{frame}");
    let walked = [
        "↑↓ scroll",
        "↑↓ line",
        "↑↓ account",
        "↑↓ line",
        "↑↓ line",
        "⏎ tax tables",
    ];
    for hint in walked {
        press_key(&mut app, Key::Tab);
        let frame = composed_frame(&app);
        assert!(frame.contains(hint), "⇥ walks the year's panes: {frame}");
    }
}

#[test]
fn the_ledger_keeps_its_rows_after_a_visit_elsewhere() {
    let mut app = headless_app(SIZE);
    show(&mut app, Page::Ledger);
    app.update();
    show(&mut app, Page::Overview);
    app.update();
    show(&mut app, Page::Ledger);
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("Net worth"), "the header survives: {frame}");
    assert!(frame.contains("2026"), "the first year survives: {frame}");
}

#[test]
fn r_reloads_edits_and_keeps_the_view_on_failure() {
    let mut app = headless_app(SIZE);
    let plan_path = app.world().resource::<Session>().plan_path.clone().unwrap();
    let renamed = support::TEST_PLAN.replace("name = \"test-plan\"", "name = \"edited-plan\"");
    std::fs::write(&plan_path, renamed).unwrap();
    press_key(&mut app, character('r'));
    app.update();
    let frame = composed_frame(&app);
    assert_eq!(plan_name(&app), "edited-plan");
    assert!(frame.contains("plan reloaded"), "{frame}");
    let broken = support::TEST_PLAN.replace("inflation = 0.025", "inflation = 9.0");
    std::fs::write(&plan_path, broken).unwrap();
    press_key(&mut app, character('r'));
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("reload failed"), "{frame}");
    assert_eq!(plan_name(&app), "edited-plan", "last good view survives");
}

#[test]
fn a_disk_change_waits_behind_an_unsaved_draft() {
    let mut app = headless_app(SIZE);
    let plan_path = app.world().resource::<Session>().plan_path.clone().unwrap();
    edit_draft(&mut app, |plan| {
        plan.plan.name = Some("draft-plan".to_owned());
    });
    let renamed = support::TEST_PLAN.replace("name = \"test-plan\"", "name = \"edited-plan\"");
    change_on_disk(&mut app, &plan_path, &renamed);
    let_pass(
        &mut app,
        Duration::from_secs_f32(super::watch::POLL_SECONDS),
    );
    assert_eq!(
        plan_name(&app),
        "draft-plan",
        "the draft is not overwritten"
    );
    let warned = said(&app)
        .iter()
        .filter(|text| text.contains("plan changed on disk"))
        .count();
    assert_eq!(warned, 1, "said once, not every beat");
}

#[test]
fn a_disk_change_is_followed_on_the_beat() {
    let mut app = headless_app(SIZE);
    let plan_path = app.world().resource::<Session>().plan_path.clone().unwrap();
    let renamed = support::TEST_PLAN.replace("name = \"test-plan\"", "name = \"edited-plan\"");
    change_on_disk(&mut app, &plan_path, &renamed);
    assert_eq!(plan_name(&app), "edited-plan");
}

#[test]
fn a_failed_reload_watches_the_chain_as_it_now_reads() {
    let mut app = headless_app(SIZE);
    let plan_path = app.world().resource::<Session>().plan_path.clone().unwrap();
    let base = plan_path.with_file_name("base.toml");
    let broken = support::TEST_PLAN.replace("inflation = 0.025", "inflation = 9.0");
    std::fs::write(&base, broken).unwrap();
    change_on_disk(&mut app, &plan_path, &support::scenario_over("base.toml"));
    assert!(
        said(&app).iter().any(|text| text.contains("reload failed")),
        "{:?}",
        said(&app)
    );
    change_on_disk(&mut app, &base, support::TEST_PLAN);
    assert_eq!(plan_name(&app), "variant", "fixing the new base reloads");
}

#[test]
fn n_toggles_the_dollar_basis() {
    let mut app = headless_app(SIZE);
    press_key(&mut app, character('n'));
    let frame = composed_frame(&app);
    assert!(frame.contains("future dollars"), "{frame}");
    press_key(&mut app, character('n'));
    let frame = composed_frame(&app);
    assert!(frame.contains("today's dollars"), "{frame}");
}

fn edit_draft(app: &mut App, edit: impl Fn(&mut Plan) + Send + Sync + 'static) {
    commit_edit(app, edit);
    app.update();
    app.update();
}

#[test]
fn draft_edits_reproject_live_and_save_canonically() {
    let mut app = headless_app(SIZE);
    let plan_path = app.world().resource::<Session>().plan_path.clone().unwrap();
    edit_draft(&mut app, |plan| {
        plan.plan.name = Some("draft-plan".to_owned());
    });
    assert_eq!(plan_name(&app), "draft-plan", "live re-projection");
    assert!(
        std::fs::read_to_string(&plan_path)
            .unwrap()
            .contains("test-plan"),
        "nothing written before save"
    );
    edit_draft(&mut app, |plan| plan.plan.inflation = 9.0);
    let frame = composed_frame(&app);
    assert_eq!(
        plan_name(&app),
        "draft-plan",
        "invalid draft holds the view"
    );
    assert!(
        frame.contains("Settings › Inflation"),
        "first issue shown: {frame}"
    );
    press_key_with(&mut app, character('s'), CTRL);
    let frame = composed_frame(&app);
    assert!(frame.contains("not saved, 1 issue"), "{frame}");
    edit_draft(&mut app, |plan| plan.plan.inflation = 0.03);
    press_key_with(&mut app, character('s'), CTRL);
    let frame = composed_frame(&app);
    assert!(frame.contains("saved "), "{frame}");
    let written = std::fs::read_to_string(&plan_path).unwrap();
    let expected = app
        .world()
        .resource::<Draft>()
        .plan
        .to_toml_string()
        .unwrap();
    assert_eq!(written, expected, "canonical TOML on disk");
    press_key(&mut app, character('r'));
    let frame = composed_frame(&app);
    assert!(frame.contains("plan reloaded"), "{frame}");
    assert_eq!(plan_name(&app), "draft-plan");
    press_key_with(&mut app, character('s'), CTRL);
    assert_eq!(
        std::fs::read_to_string(&plan_path).unwrap(),
        written,
        "saving again is byte-identical"
    );
}

#[test]
fn quitting_a_dirty_draft_asks_first() {
    let mut app = headless_app(SIZE);
    edit_draft(&mut app, |plan| {
        plan.plan.name = Some("draft-plan".to_owned());
    });
    press_key(&mut app, character('q'));
    assert!(app.should_exit().is_none());
    let frame = composed_frame(&app);
    assert!(frame.contains("lose the unsaved changes"), "{frame}");
    press_key(&mut app, character('q'));
    assert!(app.should_exit().is_none(), "the dialog owns the keyboard");
    press_key(&mut app, Key::Escape);
    assert!(app.should_exit().is_none());
    press_key(&mut app, character('q'));
    press_key(&mut app, Key::Enter);
    assert!(app.should_exit().is_some());
}
