//! Composed-frame snapshots: what each page draws, at the smallest
//! terminal the shell lays out in and at a full-screen one.

use bevy_app::App;
use bevy_ecs::prelude::Mut;
use bevy_input::keyboard::Key;
use plurimus::terminal::TerminalSize;

use crate::client::setup::BenefitFrom;
use crate::client::setup::steps::{CHECK, STEPS};

use super::compare::Compared;
use super::edit::tests::open;
use super::nav::Page;
use super::session::Session;
use super::support::{
    CTRL, FEW_TRIALS, Headless, ROOMY, SETTLING_TICKS, SIZE, TALL, cell_of, character, click,
    commit_edit, composed_frame, headless_app_at, let_pass, press_key, press_key_with,
    scratch_workspace, searched_app, show, type_text,
};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/full.toml");

fn fixture_app(size: TerminalSize) -> Headless {
    let mut app = headless_app_at(FIXTURE.into(), size);
    app.update();
    app
}

fn fixture_text() -> String {
    std::fs::read_to_string(FIXTURE).unwrap()
}

/// The full fixture under its own name, its searches answered.
fn searched_fixture(size: TerminalSize) -> Headless {
    let path = scratch_workspace("").join("full.toml");
    searched_app(path, &fixture_text(), size)
}

/// Named for the size it was drawn at, so a snapshot cannot outlive the
/// constant that sized it.
fn assert_frame(name: &str, size: TerminalSize, app: &App) {
    let name = format!("{name}_{}x{}", size.cols, size.rows);
    insta::assert_snapshot!(name, composed_frame(app));
}

/// Every page, and the Overview's chart in each view `v` turns to after
/// the balances.
#[test]
fn every_page_draws_its_frame() {
    for size in [SIZE, ROOMY] {
        let mut app = searched_fixture(size);
        for page in Page::ALL {
            show(&mut app, page);
            // A tool's page searches on a thread of its own; its frame is
            // the one the answer leaves.
            super::tools::settle_all(&mut app);
            assert_frame(page.label(), size, &app);
            if page == Page::Overview {
                for view in ["net_worth", "income_taxes", "markets"] {
                    press_key(&mut app, character('v'));
                    app.update();
                    assert_frame(&format!("overview_{view}"), size, &app);
                }
                // Back to the balances.
                press_key(&mut app, character('v'));
            }
        }
    }
}

/// The Ledger past its first frame, on a year with a milestone, a ladder
/// step and money drawn.
fn drawing_ledger(size: TerminalSize) -> Headless {
    let mut app = fixture_app(size);
    show(&mut app, Page::Ledger);
    for _ in 0..16 {
        press_key(&mut app, Key::ArrowDown);
    }
    settle(&mut app);
    app
}

/// A drawing year on a landscape page and a portrait one, and the table
/// under each column set `c` turns to.
#[test]
fn the_ledger_draws_a_drawing_year_in_each_shape_and_each_column_set() {
    assert_frame("ledger_drawing", TALL, &drawing_ledger(TALL));
    let mut app = drawing_ledger(ROOMY);
    assert_frame("ledger_drawing", ROOMY, &app);
    for set in ["accounts", "tax"] {
        press_key(&mut app, character('c'));
        settle(&mut app);
        assert_frame(&format!("ledger_table_{set}"), ROOMY, &app);
    }
}

/// The Overview of a plan that runs short and pays into its 401(k) past
/// the limit.
#[test]
fn the_overview_draws_what_needs_attention() {
    let plan = super::support::TEST_PLAN.replace("amount = 60000", "amount = 90000");
    let plan =
        format!("{plan}\n[[contributions]]\nid = \"deferral\"\nto = \"k\"\namount = 50000\n");
    for size in [SIZE, ROOMY] {
        let path = scratch_workspace(&plan).join("plan.toml");
        let app = searched_app(path, &plan, size);
        assert_frame("overview_attention", size, &app);
    }
}

/// The new plan's first question, past the welcome, a set of flags, the
/// statement step with the statement picked, the check its last question
/// continues to, and the finish once the plan is made, with no document
/// beneath them.
#[test]
fn the_new_plan_questions_draw_their_frames() {
    for size in [SIZE, ROOMY] {
        let mut app = headless_app_at(scratch_workspace(super::support::TEST_PLAN), size);
        press_key(&mut app, Key::Escape);
        settle(&mut app);
        press_key(&mut app, Key::Enter);
        settle(&mut app);
        assert_frame("new_plan", size, &app);
        walk_to(&mut app, step_titled("accounts"));
        assert_frame("new_plan_flags", size, &app);
        walk_to(&mut app, step_titled("benefit"));
        let (x, y) = cell_of(&app, BenefitFrom::Statement.label());
        click(&mut app, x, y);
        settle(&mut app);
        assert_frame("new_plan_statement", size, &app);
        walk_to(&mut app, CHECK.title);
        assert_frame("new_plan_check", size, &app);
        let (x, y) = cell_of(&app, "Create");
        click(&mut app, x, y);
        settle(&mut app);
        type_text(&mut app, "ours");
        press_key(&mut app, Key::Enter);
        settle(&mut app);
        assert_frame("new_plan_finish", size, &app);
    }
}

fn step_titled(slug: &str) -> &'static str {
    let step = STEPS.iter().find(|step| step.slug == slug);
    step.expect("a step of that slug").title
}

/// Continues through the questions until the one titled `title`.
fn walk_to(app: &mut App, title: &str) {
    for _ in 0..STEPS.len() {
        if composed_frame(app).contains(title) {
            return;
        }
        press_key(app, Key::Enter);
        settle(app);
    }
    panic!("never asked {title}");
}

#[test]
fn an_open_item_draws_its_overlay() {
    for size in [SIZE, ROOMY] {
        let mut app = fixture_app(size);
        open(&mut app, Page::Accounts);
        let frame = composed_frame(&app);
        assert!(frame.contains("Edit cash"), "the item is open: {frame}");
        assert_frame("accounts_item", size, &app);
    }
}

#[test]
fn an_open_select_draws_its_menu_over_the_form() {
    let mut app = fixture_app(ROOMY);
    open(&mut app, Page::Accounts);
    press_key(&mut app, Key::Tab);
    press_key(&mut app, Key::Tab);
    press_key(&mut app, character(' '));
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains(" SIMPLE IRA "), "the menu is open: {frame}");
    assert_frame("accounts_select", ROOMY, &app);
}

#[test]
fn a_question_draws_its_dialog() {
    let mut app = fixture_app(SIZE);
    show(&mut app, Page::Accounts);
    press_key(&mut app, character('d'));
    app.update();
    assert_frame("accounts_delete", SIZE, &app);
}

#[test]
fn the_picker_draws_its_caret_where_it_stands() {
    let mut app = fixture_app(SIZE);
    press_key(&mut app, character(':'));
    type_text(&mut app, "ta");
    press_key(&mut app, Key::ArrowLeft);
    type_text(&mut app, "x");
    app.update();
    let frame = composed_frame(&app);
    assert!(frame.contains("> txa"), "{frame}");
    assert!(
        !frame.contains("txa█"),
        "the caret is before the a: {frame}"
    );
}

/// The command picker over the page, closed, then the issues panel over
/// a broken draft in the same app.
#[test]
fn the_picker_and_the_issues_panel_draw_over_the_page() {
    let mut app = searched_fixture(SIZE);
    press_key(&mut app, character(':'));
    type_text(&mut app, "page");
    app.update();
    assert_frame("commands_picker", SIZE, &app);
    press_key(&mut app, Key::Escape);
    commit_edit(&mut app, |plan| {
        plan.accounts[1].balance = -1;
        plan.plan.inflation = 9.0;
    });
    press_key(&mut app, character('i'));
    app.update();
    assert_frame("issues", SIZE, &app);
}

#[test]
fn the_workspace_picker_draws_over_the_empty_shell_and_over_a_page() {
    let dir = scratch_workspace(&fixture_text());

    for size in [SIZE, ROOMY] {
        let mut app = headless_app_at(dir.clone(), size);
        app.update();
        app.update();
        if size == SIZE {
            assert_frame("open_picker_empty", size, &app);
        }
        press_key(&mut app, Key::Escape);
        assert_frame("empty_shell", size, &app);
    }

    let mut app = searched_app(dir.join("plan.toml"), &fixture_text(), SIZE);
    press_key_with(&mut app, character('o'), CTRL);
    app.update();
    assert_frame("open_picker", SIZE, &app);
}

#[test]
fn the_statement_picker_draws_over_the_people_page() {
    let mut app = fixture_app(SIZE);
    show(&mut app, Page::People);
    press_key(&mut app, character('e'));
    app.update();
    assert_frame("people_import", SIZE, &app);
}

/// Each view `v` turns a market tool's chart pane to.
#[test]
fn every_market_view_draws_its_frame() {
    for size in [SIZE, ROOMY] {
        let mut app = fixture_app(size);
        for (page, views) in [
            (
                Page::MonteCarlo,
                ["by_year", "still_funded", "endings"].as_slice(),
            ),
            (Page::Historical, ["still_funded", "endings"].as_slice()),
        ] {
            show(&mut app, page);
            super::tools::settle_all(&mut app);
            for view in views {
                press_key(&mut app, character('v'));
                assert_frame(&format!("{}_{view}", page.label()), size, &app);
            }
            press_key(&mut app, character('v'));
        }
    }
}

/// The Compare page over the full fixture, the scenario `text` compared
/// with it as `name`.
fn comparing(size: TerminalSize, name: &str, text: &str) -> Headless {
    let plan = fixture_text() + FEW_TRIALS;
    let dir = scratch_workspace(&plan);
    std::fs::write(dir.join(name), text).unwrap();
    let mut app = headless_app_at(dir.join("plan.toml"), size);
    show(&mut app, Page::Compare);
    app.world_mut()
        .resource_scope(|world, mut compared: Mut<Compared>| {
            compared.take_in(dir.join(name), world.resource::<Session>())
        })
        .unwrap();
    app
}

fn settle(app: &mut App) {
    for _ in 0..SETTLING_TICKS {
        app.update();
    }
    super::tools::settle_all(app);
}

const RICHER: &str =
    "schema = 1\nbase = \"plan.toml\"\n\n[[accounts]]\nid = \"brokerage\"\nbalance = 900000\n";

/// The Compare page with a scenario over the document beside it, in
/// each view `v` turns to.
#[test]
fn a_compared_plan_draws_its_row_and_line() {
    for size in [SIZE, ROOMY] {
        let mut app = comparing(size, "richer.toml", RICHER);
        settle(&mut app);
        assert_frame("compare_one", size, &app);
        for view in ["grid", "by_year"] {
            press_key(&mut app, character('v'));
            assert_frame(&format!("compare_one_{view}"), size, &app);
        }
    }
}

/// The Compare page under difference, a poorer scenario beside the
/// document, so its line runs below zero.
#[test]
fn a_poorer_plan_under_difference_draws_below_zero() {
    let poorer = "schema = 1\nbase = \"plan.toml\"\n\n[[accounts]]\nid = \"brokerage\"\nbalance = 100000\nbasis = 80000\n";
    for size in [SIZE, ROOMY] {
        let mut app = comparing(size, "poorer.toml", poorer);
        press_key(&mut app, character('d'));
        settle(&mut app);
        assert_frame("compare_difference", size, &app);
    }
}

/// A compared file broken on disk after it was read: its row keeps its
/// figures, named in the colour of what went wrong, and the pane says why.
#[test]
fn a_compared_file_that_fails_to_read_again_is_marked() {
    let mut app = comparing(SIZE, "richer.toml", RICHER);
    let workspace = app.world().resource::<Session>().workspace().to_path_buf();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let broken = format!("{RICHER}\n[plan]\ninflation = 9.0\n");
    std::fs::write(workspace.join("richer.toml"), broken).unwrap();
    let_pass(
        &mut app,
        std::time::Duration::from_secs_f32(super::watch::POLL_SECONDS),
    );
    settle(&mut app);
    assert_frame("compare_marked", SIZE, &app);
}

const CHANGED: &str = r#"schema = 1
base = "plan.toml"

[[income]]
id = "ss-jordan"
start = { age = 70, owner = "jordan" }

[[expenses]]
id = "travel"
remove = true

[[conversions]]
id = "roth-2027"
from = "fid-401k"
to = "roth-ira"
amount = 20000
start = { date = 2027-01-01 }
end = { date = 2030-01-01 }
"#;

/// The Changes pane on a scenario over the document: an item changed,
/// one removed and one added.
#[test]
fn a_compared_scenario_lists_what_it_changes() {
    for size in [SIZE, ROOMY] {
        let mut app = comparing(size, "changed.toml", CHANGED);
        app.update();
        press_key(&mut app, Key::ArrowDown);
        settle(&mut app);
        assert_frame("compare_changes", size, &app);
    }
}
