//! Starting a plan: a page asking a household's shape a question at a
//! time, between a welcome and a check of the answers. It stands while
//! the shell holds no document, and over one whenever a new plan is asked
//! for. Creating the plan names it, writes it and opens it.

mod check;
mod finish;
mod page;
mod statement;
mod welcome;

pub use statement::read as read_statement;

use crate::client::setup::steps::{self, Step};
use crate::client::setup::{self, FIELDS, SetupAnswers};

use std::path::PathBuf;

use toml::Table;

use crate::engine::plan::Plan;
use bevy_app::{App, Update};
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy_ecs::prelude::{Commands, In, IntoScheduleConfigs, Res, ResMut, Resource, World};

use super::command::Outcome;
use super::confirm::{Answer, Confirm};
use super::documents::{self, Browsing};
use super::edit::{self, Draft, EditSession, FormButton, Ops};
use super::journal;
use super::nav::{Composing, LastShown, PageSystems, ShownSurface};
use super::overlay;
use super::session::{Session, Today};
use super::success::ShownBeside;

pub fn plugin(app: &mut App) {
    app.init_resource::<Composed>();
    app.init_resource::<Wizard>();
    app.add_plugins((page::plugin, welcome::plugin));
    app.init_resource::<statement::Reading>();
    app.add_systems(
        Update,
        (leave_for_a_document, land_in_the_plan, follow_the_finish)
            .chain()
            .in_set(PageSystems::Turn),
    );
    app.add_systems(
        Update,
        (page::rebuild, keep_the_step_open, statement::offer)
            .chain()
            .before(edit::EditSystems::Seed),
    );
}

const TITLE: &str = "New plan";
const BACK: &str = "Back";
const CONTINUE: &str = "Continue";
const CANCEL: &str = "Cancel";
const CREATE: &str = "Create";

/// Where the questions stand: the welcome, a question, a question gone
/// back to from the check, or the check.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Wizard {
    #[default]
    Welcome,
    Question(&'static str),
    /// A question asked again from the check, or one a changed answer
    /// newly asks: Continue goes on to the next of those, then back to the
    /// check, and Back straight to it.
    Changing(&'static str),
    Check,
    /// The plan just made.
    Finish,
}

impl Wizard {
    /// The question on show, where one is.
    fn step(self) -> Option<&'static Step> {
        match self {
            Self::Question(slug) | Self::Changing(slug) => {
                steps::STEPS.iter().find(|step| step.slug == slug)
            }
            Self::Welcome | Self::Check | Self::Finish => None,
        }
    }

    /// The form the screen asks its answers in: the question's fields.
    fn ops(self) -> Option<Ops> {
        step_ops(self.step()?)
    }
}

/// The form `step` is asked in: its fields, a run of the answers', over
/// Back and Continue.
fn step_ops(step: &Step) -> Option<Ops> {
    let first = FIELDS.iter().position(|spec| spec.key == step.keys[0])?;
    let fields = &FIELDS[first..first + step.keys.len()];
    let ops = Ops::tool::<SetupAnswers>(None, step.title, fields);
    Some(ops.acting([BACK, CONTINUE], act))
}

/// Every field's help says what it means in the rows a form keeps.
const _: () = assert!(
    edit::help_fits(FIELDS),
    "a field's help is missing or too long"
);

/// The plan the answers made, and the file it was written to, held from
/// the moment it is built until the shell has opened it.
#[derive(Resource, Default, Debug)]
struct Composed {
    plan: Option<Plan>,
    /// The name the plan is offered under, where it has one of its own.
    named: Option<&'static str>,
    written: Option<PathBuf>,
}

/// The `new` command: the questions stand over the shell from the first,
/// the document staying open beneath until a new one takes its place.
pub fn compose(world: &mut World) -> Outcome {
    world.resource_mut::<EditSession>().close();
    world.insert_resource(Composing(true));
    seed_answers(world);
    let asked = steps::asked(&world.resource::<Draft>().answers::<SetupAnswers>());
    let first = asked
        .first()
        .map_or(Wizard::Check, |step| Wizard::Question(step.slug));
    world.insert_resource(first);
    Outcome::Done
}

/// Blank answers start as the web app's do, with the picks a plan is made
/// with where none is taken.
fn seed_answers(world: &mut World) {
    let mut draft = world.resource_mut::<Draft>();
    if draft.answers::<SetupAnswers>().is_empty() {
        draft.set_answers::<SetupAnswers>(setup::starting_answers());
    }
}

/// Whether there are answers no plan has been made of, held or still being
/// typed, which quitting would lose.
pub fn holds_answers(draft: &Draft, editing: &EditSession) -> bool {
    let held = draft.answers::<SetupAnswers>();
    let answers = editing.stepped_answers().unwrap_or(&held);
    !answers.is_empty() && *answers != setup::starting_answers()
}

/// Holds what the open step's form holds as the answers, less what does
/// not read, and closes it; answers why that was left out.
fn keep_typed(editing: &mut EditSession, draft: &mut Draft) -> Option<String> {
    let (answers, refused) = setup::readable(editing.stepped_answers()?.clone());
    draft.set_answers::<SetupAnswers>(answers);
    editing.close();
    refused
}

/// A document opened takes the body from the questions.
fn leave_for_a_document(session: Res<Session>, mut composing: ResMut<Composing>) {
    if session.is_changed() && !session.is_empty() {
        composing.set_if_neq(Composing(false));
    }
}

/// Whether the questions are on show.
fn stands(shown: &ShownSurface) -> bool {
    shown.surface().is_none()
}

/// The screen's form is open whenever the questions stand and nothing
/// stands over them - the picker a launch opens has first say, asked of
/// the picker itself since it stands a frame after it is opened. A
/// step's form whose page has gone leaves what it holds in the answers.
fn keep_the_step_open(
    (shown, wizard, overlays, browsing): (
        ShownSurface,
        Res<Wizard>,
        Res<overlay::Focus>,
        Res<Browsing>,
    ),
    (host, mut draft): (Res<page::Host>, ResMut<Draft>),
    mut editing: ResMut<EditSession>,
    mut commands: Commands,
) {
    if !stands(&shown) {
        if editing.is_stepped()
            && let Some(reason) = keep_typed(&mut editing, &mut draft)
        {
            journal::warn(format!("not kept: {reason}"));
        }
        return;
    }
    if editing.is_open() || !overlays.is_clear() || browsing.is_open() {
        return;
    }
    if let (Some(ops), Some(host)) = (wizard.ops(), host.0) {
        commands.run_system_cached_with(edit::open_stepped, (ops, host));
    }
}

/// What a screen's buttons come to once the answers are held. Continue
/// asks a question again whose answer no plan could be made of; Back goes
/// whatever was typed, and the form has said what did not read.
fn act(which: FormButton, commands: &mut Commands) {
    commands.queue(move |world: &mut World| {
        world.resource_scope(|world, mut editing: Mut<EditSession>| {
            keep_typed(&mut editing, &mut world.resource_mut::<Draft>())
        });
        let wizard = *world.resource::<Wizard>();
        let answers = world.resource::<Draft>().answers::<SetupAnswers>();
        if which == FormButton::Apply
            && let Some(step) = wizard.step()
            && let Some(reason) = setup::refusal(&answers, step, world.resource::<Today>().0)
        {
            journal::warn(reason);
            return;
        }
        let asked = steps::asked(&answers);
        let next = match (wizard, which) {
            (Wizard::Changing(_), FormButton::Apply) => world
                .resource_mut::<check::Changed>()
                .follow_up(&asked)
                .map_or(Wizard::Check, Wizard::Changing),
            (Wizard::Changing(_), FormButton::Discard) => Wizard::Check,
            (_, FormButton::Apply) => to_next(wizard, &asked),
            (_, FormButton::Discard) => to_previous(wizard, &asked),
        };
        world.insert_resource(next);
    });
}

/// The screen after `wizard` among the steps `asked`.
fn to_next(wizard: Wizard, asked: &[&'static Step]) -> Wizard {
    let after = match wizard.step() {
        Some(step) => steps::around(asked, step.slug).and_then(|place| place.after),
        None => asked.first().map(|step| step.slug),
    };
    after.map_or(Wizard::Check, Wizard::Question)
}

/// The screen before `wizard` among the steps `asked`.
fn to_previous(wizard: Wizard, asked: &[&'static Step]) -> Wizard {
    let before = match wizard.step() {
        Some(step) => steps::around(asked, step.slug).and_then(|place| place.before),
        None => asked.last().map(|step| step.slug),
    };
    before.map_or(Wizard::Welcome, Wizard::Question)
}

/// Builds the plan the answers describe and asks what to call it - once
/// what is to become of a draft the open document does not hold is known.
/// Nothing reaches disk, and no document is left, before then.
fn create(world: &mut World) {
    let answers = world.resource::<Draft>().answers::<SetupAnswers>();
    create_from(world, answers);
}

/// Composes the plan `answers` make and asks what to name it.
fn create_from(world: &mut World, answers: Table) {
    let start_year = world.resource::<Today>().0;
    let tables = &world.resource::<Session>().tables;
    match setup::compose(answers, start_year, tables) {
        Ok((plan, named)) => {
            let mut composed = world.resource_mut::<Composed>();
            composed.plan = Some(plan);
            composed.named = named;
            let _ = world.run_system_cached(name_the_plan);
        }
        Err(message) => journal::warn(message),
    }
}

fn name_the_plan(
    (draft, session, composed): (Res<Draft>, Res<Session>, Res<Composed>),
    mut confirm: ResMut<Confirm>,
    mut commands: Commands,
) {
    let named = composed.named;
    if !draft.is_dirty() {
        commands.run_system_cached_with(documents::name_new_plan, named);
        return;
    }
    confirm.ask_among(
        format!("Save the changes to {} first?", session.file_name()),
        vec![
            Answer::closing("Cancel"),
            Answer::running("Discard", move |commands| {
                commands.run_system_cached_with(documents::name_new_plan, named);
            })
            .destructive(),
            Answer::running("Save", move |commands| {
                commands.run_system_cached_with(save_then_name, named);
            })
            .primary(),
        ],
    );
}

fn save_then_name(In(named): In<Option<&'static str>>, world: &mut World) {
    match world.run_system_cached(edit::save) {
        Ok(Outcome::Refused(reason)) => journal::warn(reason),
        _ => {
            let _ = world.run_system_cached_with(documents::name_new_plan, named);
        }
    }
}

/// Writes the composed plan under `path` and makes it the document.
pub fn write_new(In(path): In<PathBuf>, world: &mut World) {
    let mut composed = world.resource_mut::<Composed>();
    let Some(plan) = composed.plan.take() else {
        return;
    };
    let is_example = composed.named.is_some();
    let draft = Draft::validated(plan, &world.resource::<Session>().tables, false);
    let store = world.resource::<Session>().store.as_ref();
    if let Err(refusal) = edit::write_draft(store, &draft, &path) {
        journal::warn(refusal);
        return;
    }
    if documents::land(path.clone().into(), world) {
        world.resource_mut::<Composed>().written = Some(path);
        if !is_example {
            let mut draft = world.resource_mut::<Draft>();
            draft.set_answers::<SetupAnswers>(Table::new());
            world.insert_resource(check::Changed::default());
        }
    }
}

/// The file the plan was written to is the document: the shell is in the
/// plan's tab, the keyboard on its sidebar, and the next new plan starts
/// from the welcome.
fn land_in_the_plan(
    session: Res<Session>,
    mut composed: ResMut<Composed>,
    mut last: ResMut<LastShown>,
    mut commands: Commands,
) {
    if !session.is_changed() || composed.written.is_none() {
        return;
    }
    if session.plan_path != composed.written {
        return;
    }
    *composed = Composed::default();
    *last = LastShown::default();
    commands.insert_resource(Wizard::Finish);
    commands.insert_resource(Composing(true));
}

/// The finish stands until a page is turned to, and asks for the
/// document's success while it stands.
fn follow_the_finish(
    composing: Res<Composing>,
    mut wizard: ResMut<Wizard>,
    mut beside: ResMut<ShownBeside>,
) {
    if !composing.0 && *wizard == Wizard::Finish {
        *wizard = Wizard::Welcome;
    }
    beside.set_if_neq(ShownBeside(*wizard == Wizard::Finish));
}

#[cfg(test)]
mod tests;
