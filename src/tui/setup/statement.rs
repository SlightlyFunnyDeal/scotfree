//! A Social Security statement read into the answers, from the step that
//! asks where a benefit comes from once the statement is the source picked.

use std::path::PathBuf;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{Commands, Component, Entity, In, On, Query, Res, ResMut, Resource, With};
use plurimus::ui::Activate;
use plurimus::widgets::button;
use toml::Value;

use super::{SetupAnswers, Wizard};
use crate::client::setup::BenefitFrom;
use crate::client::setup::statement::import;
use crate::client::setup::steps::{STATEMENT_BY_FOLDER, Step};
use crate::tui::documents::{Browsing, Pickers};
use crate::tui::edit::{Draft, EditSession};
use crate::tui::hints::Hints;
use crate::tui::journal;
use crate::tui::layout::{button_node, placed};
use crate::tui::session::Session;

/// What the button that reads a statement says.
pub(super) const READ: &str = "Read a statement";

const HINTS: Hints = Hints(&[("⇥", "next"), ("⏎", "read")]);

/// Where a file reaches the planner only through its own folder, which
/// the first person's statement step then says how to fill.
const IS_BY_FOLDER: bool = cfg!(target_os = "android");

/// The row under a question's lead that offers a statement's reading.
#[derive(Component, Debug)]
pub(super) struct Slot;

/// Whose statement is being picked: the partner's where `true`. Held from
/// the press to the pick.
#[derive(Resource, Default)]
pub struct Reading(Option<bool>);

/// What `step` leads with: on a device whose files reach the planner by
/// its folder, the first person's statement step says how to put one there.
pub(super) fn lead(step: &Step) -> &'static str {
    if IS_BY_FOLDER && step.statement == Some(false) {
        STATEMENT_BY_FOLDER
    } else {
        step.lead
    }
}

/// Whose statement the step on show would read: the person its benefit's
/// source is the statement for, while the form holds that source.
fn whose(wizard: Wizard, session: &EditSession) -> Option<bool> {
    let step = wizard.step()?;
    let is_partner = step.statement?;
    // A statement step asks where the benefit comes from first.
    let source = session
        .stepped_answers()?
        .get(step.keys[0])
        .and_then(Value::as_str);
    (source == Some(BenefitFrom::Statement.as_str())).then_some(is_partner)
}

/// The button stands under the lead while the step would read a statement,
/// and goes once it would not.
pub(super) fn offer(
    (wizard, session): (Res<Wizard>, Res<EditSession>),
    slots: Query<(Entity, Option<&Children>), With<Slot>>,
    mut commands: Commands,
) {
    if !wizard.is_changed() && !session.is_changed() {
        return;
    }
    let is_wanted = whose(*wizard, &session).is_some();
    for (slot, offered) in &slots {
        let is_offered = offered.is_some_and(|offered| !offered.is_empty());
        if is_wanted && !is_offered {
            commands
                .spawn((
                    button(READ),
                    button_node(READ),
                    placed(),
                    HINTS,
                    ChildOf(slot),
                ))
                .observe(ask);
        } else if !is_wanted && is_offered {
            commands.entity(slot).despawn_related::<Children>();
        }
    }
}

/// The press asks which statement to read, for the person the step asks of.
fn ask(
    _: On<Activate>,
    (wizard, session): (Res<Wizard>, Res<EditSession>),
    pickers: Res<Pickers>,
    mut browsing: ResMut<Browsing>,
    mut reading: ResMut<Reading>,
) {
    reading.0 = whose(*wizard, &session);
    if reading.0.is_some() {
        browsing.open(pickers.statement);
    }
}

/// Reads the statement at `path` into the answers, what the step's fields
/// hold with it, and opens the step again on them.
pub fn read(
    In(path): In<PathBuf>,
    mut reading: ResMut<Reading>,
    files: Res<Session>,
    (mut draft, mut session): (ResMut<Draft>, ResMut<EditSession>),
) {
    let (Some(is_partner), Some(answers)) = (reading.0.take(), session.stepped_answers()) else {
        return;
    };
    let mut answers = answers.clone();
    let read = (files.store.read(&path))
        .map_err(|error| format!("{}: {error}", path.display()))
        .and_then(|xml| import(&mut answers, is_partner, &xml));
    match read {
        Ok(said) => {
            draft.set_answers::<SetupAnswers>(answers);
            session.close();
            journal::say(said);
        }
        Err(reason) => journal::warn(format!("not read: {reason}")),
    }
}
