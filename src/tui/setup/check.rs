//! The check: every answer read back under its section, ⏎ on one asking
//! its question again, and Create beneath.

use bevy_app::{App, Update};
use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, On, Query, Res, With, World};
use bevy_input::keyboard::KeyboardInput;
use bevy_input_focus::{FocusCause, FocusedInput, InputFocus};
use plurimus::input::HeldModifiers;
use plurimus::ratatui_core::style::{Modifier, Style};
use plurimus::ui::Activate;
use plurimus::ui::keys::first_bound;
use plurimus::ui::style::UiStyle;
use plurimus::widgets::{ActiveDescendant, button};

use super::{BACK, CREATE, SetupAnswers, Wizard, create, to_previous};
use crate::client::forms::details;
use crate::client::setup::steps;
use crate::tui::edit::{Draft, OPEN_KEYS};
use crate::tui::grid::{self, Grid};
use crate::tui::hints::Hints;
use crate::tui::layout::{Emphasis, button_node, placed, spawn_button_row};
use crate::tui::nav::FocusStop;
use crate::tui::tabulate;

pub fn plugin(app: &mut App) {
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

/// The question a row of the answers is asked by.
#[derive(Component, Debug)]
struct AskedBy(&'static str);

const HINTS: Hints = Hints(&[("↑↓", "move"), ("⏎", "change")]);
/// A field read out as what its blank stands for, dimmed beside the
/// values given.
const UNSTATED: Style = Style::new().add_modifier(Modifier::DIM);
const GATHERED: &str = "  ";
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
/// questions in it.
fn fill(draft: Res<Draft>, grids: Query<(Ref<Answers>, &Grid)>, mut commands: Commands) {
    for (answers, grid) in &grids {
        if !answers.is_added() && !draft.is_changed() {
            continue;
        }
        let table = draft.answers::<SetupAnswers>();
        let asked = steps::asked(&table);
        let mut rows = Vec::new();
        for section in steps::sections(&asked) {
            let mut questions = asked.iter().filter(|step| step.section == section);
            let first = questions.clone().next().map(|step| step.slug);
            rows.push((
                vec![section.to_owned(), String::new()],
                Some(grid::HEADING),
                first,
            ));
            for step in questions.by_ref() {
                let Some(ops) = Wizard::Question(step.slug).ops(false) else {
                    continue;
                };
                for read in details::rows(&ops.form, &table, &draft.plan) {
                    let style = read.is_unstated.then_some(UNSTATED);
                    let label = format!("{GATHERED}{}", read.label);
                    rows.push((vec![label, read.text], style, Some(step.slug)));
                }
            }
        }
        let cells: Vec<Vec<String>> = rows.iter().map(|(cells, _, _)| cells.clone()).collect();
        let columns = tabulate::labelled(&cells, GAP);
        let header = [String::new(), String::new()];
        let spawned = grid::refill(&mut commands, grid, columns, (&header, &cells), &[0, 1]);
        for (row, (_, style, slug)) in spawned.into_iter().zip(rows) {
            let mut row = commands.entity(row);
            if let Some(style) = style {
                row.insert(UiStyle(style));
            }
            if let Some(slug) = slug {
                row.insert(AskedBy(slug));
            }
        }
    }
}

/// ⏎ on an answer asks its question again, returning here after.
fn change(
    mut input: On<FocusedInput<KeyboardInput>>,
    held: HeldModifiers,
    grids: Query<&ActiveDescendant, With<Answers>>,
    rows: Query<&AskedBy>,
    mut commands: Commands,
) {
    let Ok(cursor) = grids.get(input.focused_entity) else {
        return;
    };
    if first_bound(OPEN_KEYS, &input.input, held.get()).is_none() {
        return;
    }
    input.propagate(false);
    if let Some(AskedBy(slug)) = cursor.0.and_then(|row| rows.get(row).ok()) {
        commands.insert_resource(Wizard::Changing(slug));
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
