//! The finish: the plan just made, its headline figures as the Overview
//! says them, Success run as the Overview runs it, and the pages to try
//! next, ⏎ going on to the Overview.

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, On, Query, World};
use bevy_input_focus::{FocusCause, InputFocus};
use plurimus::ui::Activate;
use plurimus::widgets::button;

use crate::tui::layout::{Emphasis, button_node, fixed, placed, spawn_button_row};
use crate::tui::nav::{FocusStop, Page, Turn};
use crate::tui::overview;

/// What the button that leaves for the Overview says.
const OVERVIEW: &str = "Go to the Overview";

/// The pages a new plan is taken to next, in the order offered.
const NEXT: [Page; 4] = [
    Page::SpendingEstimate,
    Page::SsaBenefits,
    Page::RothConversions,
    Page::MonteCarlo,
];

/// The page a button under the figures turns to.
#[derive(Component, Clone, Copy, Debug)]
struct Goes(Page);

/// The Overview's strip in `content`, over a button for each page to try
/// next and the Overview's, which takes the keyboard.
pub(super) fn spawn(commands: &mut Commands, content: Entity) {
    overview::spawn_verdict(commands, content);
    commands.spawn((fixed(1.0), ChildOf(content)));
    let next = spawn_button_row(commands, content);
    for page in NEXT {
        spawn_going(commands, next, page.title(), page);
    }
    commands.spawn((fixed(1.0), ChildOf(content)));
    let row = spawn_button_row(commands, content);
    let overview = spawn_going(commands, row, OVERVIEW, Page::Overview);
    commands.entity(overview).insert(Emphasis::Primary);
    commands.queue(move |world: &mut World| {
        world
            .resource_mut::<InputFocus>()
            .set(overview, FocusCause::Navigated);
    });
}

fn spawn_going(commands: &mut Commands, row: Entity, label: &'static str, page: Page) -> Entity {
    commands
        .spawn((
            button(label),
            Goes(page),
            button_node(label),
            placed(),
            FocusStop,
            ChildOf(row),
        ))
        .observe(go)
        .id()
}

fn go(activate: On<Activate>, goes: Query<&Goes>, mut turn: Turn) {
    if let Ok(&Goes(page)) = goes.get(activate.entity) {
        turn.to(page);
    }
}
