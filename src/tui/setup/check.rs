//! The check: every answer read back under its section, ⏎ on one asking
//! its question again, and Create beneath.

use bevy_app::{App, Update};
use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, On, Query, Res, Resource, With, World};
use bevy_input::keyboard::KeyboardInput;
use bevy_input_focus::{FocusCause, FocusedInput, InputFocus};
use plurimus::input::HeldModifiers;
use plurimus::ui::Activate;
use plurimus::ui::keys::first_bound;
use plurimus::ui::style::UiStyle;
use plurimus::widgets::{ActiveDescendant, button};

use super::{BACK, CREATE, SetupAnswers, Wizard, create, step_ops, to_previous};
use crate::client::forms::details;
use crate::client::setup::steps::{self, Step};
use crate::tui::edit::{Draft, GATHERED, OPEN_KEYS, UNSTATED};
use crate::tui::grid::{self, Grid};
use crate::tui::hints::Hints;
use crate::tui::layout::{Emphasis, button_node, placed, spawn_button_row};
use crate::tui::nav::FocusStop;
use crate::tui::tabulate;

pub fn plugin(app: &mut App) {
    app.init_resource::<Changed>();
    app.add_systems(Update, fill);
}

/// The grid the answers are read back in.
#[derive(Component, Debug)]
struct Answers;

/// What a button under the answers does.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Pressed {
    Back,
    Create,
}

/// The question a row of the answers is asked by, and what the row is
/// labelled, which tells it from the question's others.
#[derive(Component, Clone, PartialEq, Eq, Debug)]
struct AskedBy(&'static str, String);

/// What changing an answer from the check comes back to: the row it was
/// changed on, and the questions already asked, so one the change newly
/// asks is told from them.
#[derive(Resource, Default, Debug)]
pub(super) struct Changed {
    row: Option<AskedBy>,
    seen: Vec<&'static str>,
}

impl Changed {
    /// The next question of `asked` not asked before, which now is.
    pub(super) fn follow_up(&mut self, asked: &[&'static Step]) -> Option<&'static str> {
        let slug = steps::follow_up(&self.seen, asked)?.slug;
        self.seen.push(slug);
        Some(slug)
    }
}

const HINTS: Hints = Hints(&[("↑↓", "move"), ("⏎", "change")]);
const GAP: u16 = 2;

/// The answers' grid in `content`, over Back and Create.
pub fn spawn(commands: &mut Commands, content: Entity) {
    let answers = grid::spawn(commands, content);
    commands
        .entity(answers)
        .insert((Answers, FocusStop, HINTS))
        .observe(change);
    let row = spawn_button_row(commands, content);
    for (pressed, label) in [(Pressed::Back, BACK), (Pressed::Create, CREATE)] {
        let mut spawned = commands.spawn((
            button(label),
            pressed,
            button_node(label),
            placed(),
            FocusStop,
            ChildOf(row),
        ));
        spawned.observe(press);
        if pressed == Pressed::Create {
            spawned.insert(Emphasis::Primary);
        }
    }
    commands.queue(move |world: &mut World| {
        world
            .resource_mut::<InputFocus>()
            .set(answers, FocusCause::Navigated);
    });
}

/// Reads every answer back, a section's heading over the fields of the
/// questions in it, the cursor on the one last changed.
fn fill(
    draft: Res<Draft>,
    changed: Res<Changed>,
    grids: Query<(Ref<Answers>, &Grid)>,
    mut commands: Commands,
) {
    for (answers, grid) in &grids {
        if !answers.is_added() && !draft.is_changed() {
            continue;
        }
        let table = draft.answers::<SetupAnswers>();
        let asked = steps::asked(&table);
        let (mut cells, mut marks) = (Vec::new(), Vec::new());
        for section in steps::sections(&asked) {
            let questions = asked.iter().filter(|step| step.section == section);
            let first = asked.iter().find(|step| step.section == section);
            cells.push(vec![section.to_owned(), String::new()]);
            let heading = first.map(|step| AskedBy(step.slug, section.to_owned()));
            marks.push((Some(grid::HEADING), heading));
            for step in questions {
                let Some(ops) = step_ops(step) else {
                    continue;
                };
                for read in details::rows(&ops.form, &table, &draft.plan) {
                    cells.push(vec![format!("{GATHERED}{}", read.label), read.text]);
                    let asked_by = AskedBy(step.slug, read.label);
                    marks.push((read.is_unstated.then_some(UNSTATED), Some(asked_by)));
                }
            }
        }
        let columns = tabulate::labelled(&cells, GAP);
        let header = [String::new(), String::new()];
        let spawned = grid::refill(&mut commands, grid, columns, (&header, &cells), &[0, 1]);
        for (row, (style, asked_by)) in spawned.into_iter().zip(marks) {
            if asked_by.is_some() && asked_by == changed.row {
                let cursor = ActiveDescendant(Some(row));
                commands.entity(grid.root).insert(cursor);
            }
            let mut row = commands.entity(row);
            if let Some(style) = style {
                row.insert(UiStyle(style));
            }
            if let Some(asked_by) = asked_by {
                row.insert(asked_by);
            }
        }
    }
}

/// ⏎ on an answer asks its question again, returning here after.
fn change(
    mut input: On<FocusedInput<KeyboardInput>>,
    held: HeldModifiers,
    (grids, rows): (Query<&ActiveDescendant, With<Answers>>, Query<&AskedBy>),
    draft: Res<Draft>,
    mut commands: Commands,
) {
    let Ok(cursor) = grids.get(input.focused_entity) else {
        return;
    };
    if first_bound(OPEN_KEYS, &input.input, held.get()).is_none() {
        return;
    }
    input.propagate(false);
    if let Some(row) = cursor.0.and_then(|row| rows.get(row).ok()) {
        let asked = steps::asked(&draft.answers::<SetupAnswers>());
        commands.insert_resource(Changed {
            row: Some(row.clone()),
            seen: asked.iter().map(|step| step.slug).collect(),
        });
        commands.insert_resource(Wizard::Changing(row.0));
    }
}

/// Back goes to the last question asked; Create makes the plan.
fn press(activate: On<Activate>, buttons: Query<&Pressed>, mut commands: Commands) {
    let Ok(&pressed) = buttons.get(activate.entity) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        if pressed == Pressed::Create {
            create(world);
            return;
        }
        let answers = world.resource::<Draft>().answers::<SetupAnswers>();
        let previous = to_previous(Wizard::Check, &steps::asked(&answers));
        world.insert_resource(previous);
    });
}
