use crate::engine::params::TaxTables;
use crate::engine::plan::{FilingStatus, Plan};
use crate::engine::project::validate_plan;
use bevy_app::App;
use bevy_input::keyboard::Key;
use toml::Table;

use crate::client::setup::steps::{CHECK, FINISH, STEPS, WAYS, WELCOME};
use crate::client::setup::{BenefitFrom, LifeStage};

use super::{BACK, CANCEL, CONTINUE, CREATE, SetupAnswers, Wizard, statement};
use crate::tui::edit::Draft;
use crate::tui::nav::Page;
use crate::tui::session::Session;
use crate::tui::success::ShownBeside;
use crate::tui::support::{
    self, SETTLING_TICKS, SIZE, active_page, cell_of, click, commit_edit, composed_frame,
    headless_app_at, is_asking, press_key, run_command, said, scratch_workspace, type_text,
};
use crate::tui::tools::ladders::Constraints;

/// The answers a form holding `body` under this filing and stage would
/// have been applied with.
pub(super) fn as_table(filing: FilingStatus, stage: LifeStage, body: &str) -> Table {
    format!(
        "filing = \"{}\"\nstage = \"{}\"\n{body}",
        filing.as_str(),
        stage.as_str()
    )
    .parse()
    .expect("the answers are a table")
}

/// Holds `body` as the answers, as typing it in would have.
fn answer(app: &mut App, filing: FilingStatus, body: &str) {
    let table = as_table(filing, LifeStage::Working, body);
    app.world_mut()
        .resource_mut::<Draft>()
        .set_answers::<SetupAnswers>(table);
    settle(app);
}

fn settle(app: &mut App) {
    for _ in 0..SETTLING_TICKS {
        app.update();
    }
}

fn press_button(app: &mut App, label: &str) {
    let (x, y) = cell_of(app, label);
    click(app, x, y);
    settle(app);
}

fn go(app: &mut App, wizard: Wizard) {
    app.world_mut().insert_resource(wizard);
    settle(app);
}

fn at(app: &App) -> Wizard {
    *app.world().resource::<Wizard>()
}

fn answers(app: &App) -> Table {
    app.world().resource::<Draft>().answers::<SetupAnswers>()
}

/// Presses Create on the check and names the plan `name` in the picker it
/// opens.
fn create_as(app: &mut App, name: &str) {
    go(app, Wizard::Check);
    press_button(app, CREATE);
    type_text(app, name);
    press_key(app, Key::Enter);
    settle(app);
}

fn document(app: &App) -> Option<std::path::PathBuf> {
    app.world().resource::<Session>().plan_path.clone()
}

const SAM: &str = "name = \"Sam\"\nsalary = 100000\n";

/// A shell launched on a directory holding no plan.
fn empty_shell() -> (std::path::PathBuf, support::Headless) {
    let dir = scratch_workspace("");
    for held in std::fs::read_dir(&dir)
        .expect("the scratch workspace")
        .flatten()
    {
        std::fs::remove_file(held.path()).expect("a file of the fixture's");
    }
    let mut app = headless_app_at(dir.clone(), SIZE);
    settle(&mut app);
    (dir, app)
}

#[test]
fn without_a_document_the_welcome_stands_and_esc_says_nothing() {
    let (_, mut app) = empty_shell();
    let frame = composed_frame(&app);
    assert!(frame.contains(WELCOME.title), "{frame}");
    assert!(frame.contains("Every year, taxed"), "{frame}");
    assert!(!frame.contains("╭ Plan "), "no page of a plan: {frame}");
    let heard = said(&app);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(said(&app), heard, "nothing is refused");
}

#[test]
fn continue_asks_the_first_question_and_enter_keeps_what_is_typed() {
    let (_, mut app) = empty_shell();
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question(STEPS[0].slug));
    go(&mut app, Wizard::Question("name"));
    let frame = composed_frame(&app);
    assert!(frame.contains(STEPS[2].title), "{frame}");
    assert!(frame.contains("question 3 of"), "{frame}");
    type_text(&mut app, "Sam");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("birth"));
    assert_eq!(answers(&app)["name"].as_str(), Some("Sam"));
}

#[test]
fn esc_goes_back_keeping_what_is_typed() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("name"));
    type_text(&mut app, "Pat");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("stage"));
    assert_eq!(answers(&app)["name"].as_str(), Some("Pat"));
    press_button(&mut app, BACK);
    press_button(&mut app, BACK);
    assert_eq!(at(&app), Wizard::Welcome, "the first question's back");
}

#[test]
fn a_single_filer_walks_every_question_but_a_partner_s_to_the_check() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    let mut walked = Vec::new();
    while let Wizard::Question(slug) = at(&app) {
        walked.push(slug);
        assert!(walked.len() <= STEPS.len(), "{walked:?}");
        press_button(&mut app, CONTINUE);
    }
    assert_eq!(at(&app), Wizard::Check);
    assert!(walked.contains(&"spending"), "{walked:?}");
    assert!(!walked.iter().any(|slug| slug.starts_with("partner")));
    let frame = composed_frame(&app);
    assert!(
        frame.contains(CHECK.title) && frame.contains("Sam"),
        "{frame}"
    );
}

#[test]
fn enter_on_an_answer_asks_it_again_and_continue_returns_to_the_check() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Changing("household"));
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Check);
}

#[test]
fn creating_names_the_plan_writes_it_and_shows_its_figures() {
    let (dir, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    create_as(&mut app, "ours");

    let written = dir.join("ours.toml");
    let text = std::fs::read_to_string(&written).expect("the plan was written");
    let plan = Plan::from_toml_str(&text).expect("and re-reads");
    assert!(
        validate_plan(&plan, &TaxTables::embedded()).is_empty(),
        "as a plan that validates"
    );
    assert_eq!(document(&app), Some(written), "which the shell now holds");
    assert_eq!(at(&app), Wizard::Finish);
    let frame = composed_frame(&app);
    assert!(frame.contains(FINISH.title), "{frame}");
    assert!(
        frame.contains(crate::client::overview::STRIP[0]),
        "the Overview's figures: {frame}"
    );
    assert_eq!(*app.world().resource::<ShownBeside>(), ShownBeside(true));
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(active_page(&app), Page::Overview, "Enter goes on to it");
    assert!(!composed_frame(&app).contains(FINISH.title));
    assert_eq!(at(&app), Wizard::Welcome, "a new plan starts over");
    assert_eq!(*app.world().resource::<ShownBeside>(), ShownBeside(false));
}

#[test]
fn an_example_picked_on_the_welcome_is_named_after_itself() {
    let (dir, mut app) = empty_shell();
    press_button(&mut app, WAYS[1].0);
    type_text(&mut app, "starter");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert!(
        composed_frame(&app).contains("starter.toml"),
        "the name offered is the example's: {}",
        composed_frame(&app)
    );
    press_key(&mut app, Key::Enter);
    settle(&mut app);

    let written = dir.join("starter.toml");
    assert_eq!(document(&app), Some(written.clone()));
    let plan = Plan::from_toml_str(&std::fs::read_to_string(written).unwrap()).unwrap();
    let (_, _, example) = crate::client::setup::examples::named("starter.toml").unwrap();
    let example = Plan::from_toml_str(example).unwrap();
    assert_eq!(plan, example, "the example as it stands");
}

#[test]
fn answers_no_one_gave_still_make_a_plan() {
    let (dir, mut app) = empty_shell();
    create_as(&mut app, "blank");
    assert_eq!(document(&app), Some(dir.join("blank.toml")));
    let people = &app.world().resource::<Draft>().plan.household.people;
    assert_eq!(people.len(), 1, "a single filer, by default");
}

#[test]
fn a_new_plan_over_a_document_leaves_it_untouched_and_a_tab_leaves_the_questions() {
    let mut app = headless_app_at(support::scratch_plan(), SIZE);
    commit_edit(&mut app, |plan| plan.accounts[0].balance = 1);
    let held = document(&app);
    run_command(&mut app, "new");
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question(STEPS[0].slug));
    assert!(composed_frame(&app).contains(STEPS[0].title));
    assert_eq!(document(&app), held, "the document stays open beneath");
    let frame = composed_frame(&app);
    assert!(
        frame.contains("(•) Single"),
        "picked from the start: {frame}"
    );
    press_key(&mut app, Key::ArrowRight);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    press_key(&mut app, Key::ArrowDown);
    settle(&mut app);

    let (x, y) = cell_of(&app, "1 Overview");
    click(&mut app, x, y);
    settle(&mut app);
    assert!(!composed_frame(&app).contains(STEPS[1].title));
    assert_eq!(active_page(&app), Page::Overview);
    let draft = app.world().resource::<Draft>();
    assert_eq!(draft.plan.accounts[0].balance, 1, "its draft as it was");
    assert!(draft.is_dirty(), "and still to be saved");
    let held = answers(&app);
    assert_eq!(held["filing"].as_str(), Some("married-joint"), "they wait");
    assert_eq!(
        held["stage"].as_str(),
        Some("retired"),
        "the one not yet continued too"
    );
}

#[test]
fn a_document_s_commands_wait_while_the_questions_stand_over_it() {
    let mut app = headless_app_at(support::scratch_plan(), SIZE);
    commit_edit(&mut app, |plan| plan.accounts[0].balance = 1);
    run_command(&mut app, "new");
    settle(&mut app);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Welcome);
    run_command(&mut app, "undo");
    settle(&mut app);
    let warned = said(&app).last().cloned().unwrap_or_default();
    assert!(warned.contains("new plan"), "{warned}");
    let draft = app.world().resource::<Draft>();
    assert_eq!(draft.plan.accounts[0].balance, 1, "nothing undone beneath");
}

#[test]
fn esc_backs_out_of_a_new_plan_over_a_document_and_cancels_it() {
    let mut app = headless_app_at(support::scratch_plan(), SIZE);
    run_command(&mut app, "new");
    settle(&mut app);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Welcome);
    assert!(composed_frame(&app).contains(CANCEL));
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert!(!composed_frame(&app).contains(WELCOME.title));
    assert_eq!(active_page(&app), Page::Overview);
}

#[test]
fn an_unsaved_document_is_asked_about_before_the_new_plan_is_named() {
    let path = scratch_workspace(support::TEST_PLAN).join("plan.toml");
    let mut app = headless_app_at(path.clone(), SIZE);
    commit_edit(&mut app, |plan| plan.accounts[0].balance = 1);
    run_command(&mut app, "new");
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_button(&mut app, CREATE);
    assert!(is_asking(&app), "what becomes of the unsaved draft");
    let untouched = std::fs::read_to_string(&path).expect("the document");
    assert_eq!(untouched, support::TEST_PLAN, "and nothing is written yet");

    support::answer_back(&mut app, 0);
    settle(&mut app);
    let saved = std::fs::read_to_string(&path).expect("the document");
    assert_ne!(saved, support::TEST_PLAN, "saving wrote the old draft");
    type_text(&mut app, "second");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    let second = path.with_file_name("second.toml");
    assert_eq!(document(&app), Some(second), "and then the new plan opens");
    let people = &app.world().resource::<Draft>().plan.household.people;
    assert_eq!(people[0].id, "sam-1", "as the plan the answers made");
    assert_eq!(
        std::fs::read_to_string(&path).expect("the document"),
        saved,
        "the old document as it was saved"
    );
}

#[test]
fn a_name_not_given_returns_to_the_check_with_its_answers() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_button(&mut app, CREATE);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(document(&app), None, "nothing was written");
    let frame = composed_frame(&app);
    assert!(
        frame.contains(CHECK.title) && frame.contains("Sam"),
        "{frame}"
    );
}

#[test]
fn the_answers_are_kept_apart_from_the_optimizer_s() {
    let mut app = headless_app_at(support::scratch_plan(), SIZE);
    let constraints: Table = "bracket = 22".parse().expect("a table");
    app.world_mut()
        .resource_mut::<Draft>()
        .set_answers::<Constraints>(constraints.clone());
    run_command(&mut app, "new");
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_button(&mut app, CREATE);
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    let draft = app.world().resource::<Draft>();
    assert_eq!(draft.answers::<Constraints>(), constraints);
}

#[test]
fn a_document_opened_over_the_questions_takes_the_body() {
    let path = support::scratch_plan();
    let mut app = headless_app_at(path.clone(), SIZE);
    run_command(&mut app, "new");
    settle(&mut app);
    assert!(composed_frame(&app).contains(STEPS[0].title));
    crate::tui::documents::land(path.into(), app.world_mut());
    settle(&mut app);
    assert!(!composed_frame(&app).contains(STEPS[0].title));
}

#[test]
fn a_pick_of_a_few_is_a_column_the_arrows_move_through() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("household"));
    let frame = composed_frame(&app);
    assert!(frame.contains("( ) Single"), "every offer on show: {frame}");
    press_key(&mut app, Key::ArrowDown);
    settle(&mut app);
    assert!(composed_frame(&app).contains("(•) Single"));
    press_key(&mut app, Key::ArrowDown);
    settle(&mut app);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("stage"), "Enter goes on");
    assert_eq!(answers(&app)["filing"].as_str(), Some("married-joint"));
    press_button(&mut app, BACK);
    press_button(&mut app, "Single");
    assert!(composed_frame(&app).contains("(•) Single"), "or a click");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(answers(&app)["filing"].as_str(), Some("single"));
}

#[test]
fn a_statement_picked_on_its_step_is_read_into_the_answers() {
    let statement =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/statement.xml");
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("benefit"));
    assert!(
        !composed_frame(&app).contains(statement::READ),
        "only once it is the source"
    );
    press_button(&mut app, BenefitFrom::Statement.label());
    press_button(&mut app, statement::READ);
    let frame = composed_frame(&app);
    assert!(frame.contains("Read statement from"), "{frame}");
    type_text(&mut app, statement.to_str().unwrap());
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(
        at(&app),
        Wizard::Question("benefit"),
        "the step asked again"
    );
    let answers = answers(&app);
    assert!(
        answers.get("birth").is_some_and(toml::Value::is_datetime),
        "{answers:?}"
    );
    assert_eq!(
        answers["earnings"].as_table().map(toml::Table::len),
        Some(3)
    );
    let frame = composed_frame(&app);
    assert!(frame.contains("(•) Your statement"), "{frame}");
    let field = crate::client::setup::FIELDS
        .iter()
        .find(|spec| spec.key == "benefit_from");
    let label = field.expect("the source's field").label;
    assert_eq!(
        frame.matches(label).count(),
        1,
        "the step's one form: {frame}"
    );
}

#[test]
fn a_page_to_try_next_is_turned_to_from_the_finish() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    create_as(&mut app, "ours");
    press_button(&mut app, Page::MonteCarlo.title());
    assert_eq!(active_page(&app), Page::MonteCarlo);
    assert_eq!(at(&app), Wizard::Welcome);
}

#[test]
fn the_welcome_s_ways_are_walked_by_the_arrows_and_each_goes_on() {
    let (_, mut app) = empty_shell();
    let frame = composed_frame(&app);
    assert!(!frame.contains(CONTINUE), "the ways, not Continue: {frame}");
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    let picking = app.world().resource::<crate::tui::picker::Picking>();
    assert!(picking.is_open(), "the examples, to pick one");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert!(support::is_browsing(&app), "the plan files, to open one");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::ArrowUp);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question(STEPS[0].slug), "the questions");
}

#[test]
fn an_example_left_unnamed_leaves_the_questions_as_they_were() {
    let (_, mut app) = empty_shell();
    press_button(&mut app, WAYS[1].0);
    type_text(&mut app, "starter");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert!(support::is_browsing(&app), "asked what to name it");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert!(
        !answers(&app).contains_key("example"),
        "{:?}",
        answers(&app)
    );
    press_button(&mut app, WAYS[0].0);
    assert_eq!(at(&app), Wizard::Question(STEPS[0].slug));
}

#[test]
fn tab_reaches_back_and_continue_from_a_question() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("name"));
    type_text(&mut app, "Pat");
    press_key(&mut app, Key::Tab);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(
        at(&app),
        Wizard::Question("stage"),
        "Back, under the keyboard"
    );
    assert_eq!(answers(&app)["name"].as_str(), Some("Pat"));
    go(&mut app, Wizard::Question("name"));
    press_key(&mut app, Key::Tab);
    press_key(&mut app, Key::Tab);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(
        at(&app),
        Wizard::Question("birth"),
        "Continue, under the keyboard"
    );
}

#[test]
fn tab_reaches_the_check_s_buttons_from_its_answers() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_key(&mut app, Key::Tab);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    let last = STEPS.last().map(|step| step.slug);
    assert_eq!(at(&app).step().map(|step| step.slug), last, "Back");
}

#[test]
fn shift_tab_walks_the_finish_s_buttons() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    create_as(&mut app, "ours");
    support::press_key_with(&mut app, Key::Tab, support::SHIFT);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(active_page(&app), Page::MonteCarlo);
}

#[test]
fn tab_reaches_the_statement_s_button() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("benefit"));
    press_button(&mut app, BenefitFrom::Statement.label());
    support::press_key_with(&mut app, Key::Tab, support::SHIFT);
    settle(&mut app);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert!(support::is_browsing(&app), "{}", composed_frame(&app));
}

#[test]
fn space_ticks_a_box_as_a_terminal_and_as_a_window_sends_it() {
    for space in [Key::Space, Key::Character(" ".into())] {
        let (_, mut app) = empty_shell();
        go(&mut app, Wizard::Question("accounts"));
        press_key(&mut app, space);
        press_key(&mut app, Key::Enter);
        settle(&mut app);
        assert_eq!(answers(&app)["has_workplace"].as_bool(), Some(true));
    }
}

#[test]
fn an_answer_that_does_not_read_holds_continue_but_not_back() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("birth"));
    type_text(&mut app, "July 1980");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("birth"));
    let warned = said(&app).last().cloned().unwrap_or_default();
    assert!(warned.contains("such as 1975-06-14"), "{warned}");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("name"));
    assert!(!answers(&app).contains_key("birth"), "{:?}", answers(&app));
}

#[test]
fn an_answer_out_of_range_is_asked_again() {
    let (_, mut app) = empty_shell();
    go(&mut app, Wizard::Question("claim"));
    type_text(&mut app, "75");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Question("claim"));
    let warned = said(&app).last().cloned().unwrap_or_default();
    assert!(warned.contains("from 62 to 70"), "{warned}");
    let frame = composed_frame(&app);
    assert!(frame.contains("75"), "the answer to correct: {frame}");
}

#[test]
fn a_change_on_the_check_asks_what_it_adds_and_comes_back_to_its_row() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    go(&mut app, Wizard::Check);
    press_key(&mut app, Key::ArrowDown);
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    press_key(&mut app, Key::ArrowDown);
    let mut asked = Vec::new();
    while let Wizard::Changing(slug) = at(&app) {
        asked.push(slug);
        assert!(asked.len() <= STEPS.len(), "{asked:?}");
        press_key(&mut app, Key::Enter);
        settle(&mut app);
    }
    assert_eq!(at(&app), Wizard::Check);
    assert_eq!(asked[..3], ["household", "partner-name", "partner-birth"]);
    assert!(!asked.contains(&"name"), "asked already: {asked:?}");
    let frame = composed_frame(&app);
    let cursor = frame.lines().find(|line| line.contains('▌'));
    let cursor = cursor.unwrap_or_default();
    assert!(cursor.contains("Filing status"), "{cursor}");
}

#[test]
fn quitting_asks_before_it_loses_the_answers() {
    let (_, mut app) = empty_shell();
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    run_command(&mut app, "quit");
    settle(&mut app);
    assert!(!is_asking(&app), "nothing answered yet");
    let (_, mut app) = empty_shell();
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    press_key(&mut app, Key::ArrowDown);
    settle(&mut app);
    support::invoke(&mut app, "quit");
    settle(&mut app);
    assert!(is_asking(&app), "a pick not yet continued");
}

#[test]
fn opening_a_document_keeps_the_answers_and_making_their_plan_spends_them() {
    let (_, mut app) = empty_shell();
    answer(&mut app, FilingStatus::Single, SAM);
    crate::tui::documents::land(support::scratch_plan().into(), app.world_mut());
    settle(&mut app);
    assert_eq!(answers(&app)["name"].as_str(), Some("Sam"));
    run_command(&mut app, "new");
    go(&mut app, Wizard::Check);
    // The toast that names the document opened stands over Create.
    for key in [Key::Tab, Key::Tab, Key::Enter] {
        press_key(&mut app, key);
        settle(&mut app);
    }
    type_text(&mut app, "ours");
    press_key(&mut app, Key::Enter);
    settle(&mut app);
    assert_eq!(at(&app), Wizard::Finish);
    assert_eq!(answers(&app), Table::new());
}

#[test]
fn the_pane_hint_follows_the_screen_s_stops() {
    let mut app = headless_app_at(support::scratch_plan(), SIZE);
    let hints = |app: &App| {
        let frame = composed_frame(app);
        frame.lines().last().unwrap_or_default().to_owned()
    };
    run_command(&mut app, "new");
    settle(&mut app);
    let question = hints(&app);
    assert!(!question.contains("pane"), "one stop: {question}");
    assert!(!question.contains("quit"), "q is typed: {question}");
    press_key(&mut app, Key::Escape);
    settle(&mut app);
    let welcome = hints(&app);
    assert!(welcome.contains("pane"), "the ways: {welcome}");
}
