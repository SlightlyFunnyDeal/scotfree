//! The welcome: what the planner does, then the three ways to a plan,
//! each a button that goes straight on - to the questions, to a pick of
//! the examples, or to a plan file already made.

use bevy_app::App;
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, In, On, Query, Res, ResMut, Resource, World};
use bevy_input::keyboard::KeyboardInput;
use bevy_input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy_ui::{FlexDirection, Node};
use plurimus::input::HeldModifiers;
use plurimus::ratatui_core::style::{Modifier, Style};
use plurimus::ratatui_core::text::Line;
use plurimus::ui::Activate;
use plurimus::ui::keys::first_bound;
use plurimus::widgets::button;
use toml::{Table, Value};

use super::page::{BOLD, paragraph, words};
use super::{CANCEL, SetupAnswers, Wizard, create_from, seed_answers, to_next};
use crate::client::setup::examples::EXAMPLES;
use crate::client::setup::steps::{self, FEATURES, WAYS};
use crate::tui::documents;
use crate::tui::edit::Draft;
use crate::tui::hints::Hints;
use crate::tui::layout::{Emphasis, button_node, fixed, placed, spawn_button_row, titled_rule};
use crate::tui::nav::{Composing, FocusStop};
use crate::tui::overlay::CLOSE_KEYS;
use crate::tui::picker::{Offered, Picker, Picking, ranked};
use crate::tui::session::Session;

pub fn plugin(app: &mut App) {
    let picker = Picker::new(app.world_mut(), (PICKER, "example"), list, chosen);
    app.insert_resource(Examples(picker));
}

/// The heading over the ways to start, as the web app's welcome says it.
const START: &str = "Start with a plan";
const PICKER: &str = "Start from an example";
const HINTS: Hints = Hints(&[("↑↓", "move"), ("⏎", "choose")]);
const DIM: Style = Style::new().add_modifier(Modifier::DIM);

/// Where a button of the welcome goes.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Questions,
    Example,
    Open,
    /// Back to the document the welcome stands over.
    Cancel,
}

/// The pick of an example to start from.
#[derive(Resource, Clone, Copy)]
struct Examples(Picker);

/// What the planner does in `content`, then the ways to a plan, the
/// questions' first and holding the keyboard, and Cancel beneath them
/// where the welcome stands over a document.
pub(super) fn spawn(commands: &mut Commands, content: Entity, is_over_a_document: bool) {
    for &(heading, line) in FEATURES {
        commands.spawn((words(Line::styled(heading, BOLD)), ChildOf(content)));
        commands.spawn((paragraph(line, DIM), ChildOf(content)));
    }
    commands.spawn((titled_rule(START), ChildOf(content)));
    // Each label is padded to the longest, so the buttons line up as a column.
    let widest = WAYS
        .iter()
        .map(|(label, _)| label.len())
        .max()
        .unwrap_or_default();
    let mut first = None;
    for (way, (label, line)) in [Way::Questions, Way::Example, Way::Open]
        .into_iter()
        .zip(WAYS)
    {
        let row = Node {
            flex_direction: FlexDirection::Row,
            ..fixed(1.0)
        };
        let row = commands.spawn((row, ChildOf(content))).id();
        let spawned = spawn_way(commands, row, way, &format!("{label:<widest$}"));
        let line = Line::styled(format!("  {line}"), DIM);
        commands.spawn((words(line), ChildOf(row)));
        first.get_or_insert(spawned);
    }
    if is_over_a_document {
        commands.spawn((fixed(1.0), ChildOf(content)));
        let row = spawn_button_row(commands, content);
        spawn_way(commands, row, Way::Cancel, CANCEL);
    }
    let Some(first) = first else {
        return;
    };
    commands.entity(first).insert(Emphasis::Primary);
    commands.queue(move |world: &mut World| {
        world
            .resource_mut::<InputFocus>()
            .set(first, FocusCause::Navigated);
    });
}

fn spawn_way(commands: &mut Commands, row: Entity, way: Way, label: &str) -> Entity {
    commands
        .spawn((
            button(label.to_owned()),
            way,
            button_node(label),
            placed(),
            FocusStop,
            HINTS,
            ChildOf(row),
        ))
        .observe(choose)
        .observe(leave)
        .id()
}

/// A way's button goes on to where it leads.
fn choose(activate: On<Activate>, ways: Query<&Way>, mut commands: Commands) {
    let Ok(&way) = ways.get(activate.entity) else {
        return;
    };
    commands.queue(move |world: &mut World| match way {
        Way::Questions => {
            seed_answers(world);
            let answers = world.resource::<Draft>().answers::<SetupAnswers>();
            let next = to_next(Wizard::Welcome, &steps::asked(&answers));
            world.insert_resource(next);
        }
        Way::Example => {
            let Examples(picker) = *world.resource::<Examples>();
            world.resource_mut::<Picking>().open(picker);
        }
        Way::Open => {
            let _ = world.run_system_cached(documents::open_picker);
        }
        Way::Cancel => world.insert_resource(Composing(false)),
    });
}

/// Esc goes back to the document the welcome stands over, and with none
/// does nothing: there is nowhere further back to go.
fn leave(
    mut input: On<FocusedInput<KeyboardInput>>,
    held: HeldModifiers,
    session: Res<Session>,
    mut composing: ResMut<Composing>,
) {
    if first_bound(CLOSE_KEYS, &input.input, held.get()).is_none() {
        return;
    }
    input.propagate(false);
    if !session.is_empty() {
        composing.set_if_neq(Composing(false));
    }
}

/// The examples by the household each describes.
fn list(In(query): In<String>) -> Vec<Offered> {
    let offered = EXAMPLES
        .iter()
        .enumerate()
        .map(|(at, (_, words, _))| Offered::new(at, *words));
    ranked(&query, offered)
}

/// The example picked is made the new plan, named after itself; the
/// answers held for the questions are left as they were.
fn chosen(In(at): In<usize>, mut commands: Commands) {
    let Some(&(file, _, _)) = EXAMPLES.get(at) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let mut answers = Table::new();
        answers.insert("example".to_owned(), Value::String(file.to_owned()));
        create_from(world, answers);
    });
}
