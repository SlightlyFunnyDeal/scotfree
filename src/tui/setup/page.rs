//! The page the questions are asked on: the sections down a rail on the
//! left, and beside it where the questions stand, the question and what
//! leads into it, over what the screen asks or shows.

use bevy_app::{App, Startup, Update};
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{
    Commands, Component, Entity, IntoScheduleConfigs, Local, Mut, Query, Res, ResMut, Resource,
    With, Without,
};
use bevy_ecs::system::SystemParam;
use bevy_input_focus::tab_navigation::TabGroup;
use bevy_ui::{ComputedNode, FlexDirection, Node, Val};
use plurimus::ratatui_core::style::{Modifier, Style};
use plurimus::ratatui_core::text::Line;

use super::{SetupAnswers, Wizard, check, stands, welcome};
use crate::client::setup::steps::{self, CHECK, FINISH, Screen, WELCOME};
use crate::tui::edit::{Draft, EditSession, Said};
use crate::tui::layout::{self, Body, fixed, growing};
use crate::tui::nav::{self, ShownSurface};
use crate::tui::pane::{Framed, Pane};
use crate::tui::session::Session;
use crate::tui::theme::{Repainted, Theme, say, text};

pub fn plugin(app: &mut App) {
    app.init_resource::<Host>();
    app.add_plugins(check::plugin);
    app.add_systems(Startup, spawn_page.after(layout::spawn_frame));
    app.add_systems(Update, wrap_paragraphs.in_set(Repainted));
}

/// The node a screen's content is drawn in, once the page is spawned.
#[derive(Resource, Default, Debug)]
pub struct Host(pub Option<Entity>);

/// The rail's column of sections.
#[derive(Component, Debug)]
pub(super) struct Rail;

/// The pane beside the rail, titled with the section on show.
#[derive(Component, Debug)]
pub(super) struct Asking;

/// Where the questions stand among those asked.
#[derive(Component, Debug)]
pub(super) struct Progress;

#[derive(Component, Debug)]
pub(super) struct Question;

#[derive(Component, Debug)]
pub(super) struct Lead;

/// The rail's width, borders included: the longest section's name beside
/// its mark.
const RAIL_COLS: f32 = 22.0;
const PROGRESS_COLS: usize = 24;
pub(super) const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);

/// Text wrapped to its node's width, a line a row.
#[derive(Component, Debug)]
struct Paragraph {
    text: String,
    style: Style,
}

/// A node of single `line`s.
pub(super) fn words(line: Line<'static>) -> impl bevy_ecs::bundle::Bundle {
    (Said(line), text(), fixed(1.0))
}

/// A node as tall as `text` wraps to.
pub(super) fn paragraph(text: &str, style: Style) -> impl bevy_ecs::bundle::Bundle {
    (
        Paragraph {
            text: text.to_owned(),
            style,
        },
        Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..Node::default()
        },
    )
}

fn spawn_page(bodies: Query<Entity, With<Body>>, mut host: ResMut<Host>, mut commands: Commands) {
    let Ok(body) = bodies.single() else {
        return;
    };
    let root = nav::spawn_surface(&mut commands, body, None);
    let row = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                ..growing()
            },
            ChildOf(root),
        ))
        .id();
    let pane = Pane::new(super::TITLE)
        .wide(RAIL_COLS)
        .spawn(&mut commands, row);
    // A node of its own: refilling the pane would clear the window's frame.
    let column = Node {
        flex_direction: FlexDirection::Column,
        ..growing()
    };
    commands.spawn((Rail, column, ChildOf(pane)));
    let asking = Pane::new(WELCOME.section)
        .stretching()
        .padded()
        .spawn(&mut commands, row);
    commands.entity(asking).insert(Asking);
    commands.spawn((words(Line::default()), Progress, ChildOf(asking)));
    commands.spawn((words(Line::default()), Question, ChildOf(asking)));
    commands.spawn((paragraph("", Style::new()), Lead, ChildOf(asking)));
    commands.spawn((fixed(1.0), ChildOf(asking)));
    // Tab reaches the slot's button beside the form's own group.
    let slot = (super::statement::Slot, TabGroup::new(0), Node::default());
    commands.spawn((slot, ChildOf(asking)));
    let content = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                min_height: Val::ZERO,
                ..growing()
            },
            ChildOf(asking),
        ))
        .id();
    host.0 = Some(content);
}

/// What the screen says of itself: its section, heading and lead.
fn screen_of(wizard: Wizard) -> Screen {
    match (wizard, wizard.step()) {
        (_, Some(step)) => Screen {
            section: step.section,
            title: step.title,
            lead: super::statement::lead(step),
        },
        (Wizard::Check, _) => CHECK,
        (Wizard::Finish, _) => FINISH,
        _ => WELCOME,
    }
}

/// The parts of the page that follow where the questions stand.
#[derive(SystemParam)]
pub(super) struct Parts<'w, 's> {
    asking: Query<'w, 's, Mut<'static, Framed>, With<Asking>>,
    rails: Query<'w, 's, Entity, With<Rail>>,
    progress: Query<'w, 's, Mut<'static, Said>, (With<Progress>, Without<Question>)>,
    titles: Query<'w, 's, Mut<'static, Said>, (With<Question>, Without<Progress>)>,
    leads: Query<'w, 's, Mut<'static, Paragraph>, With<Lead>>,
}

/// The page follows where the questions stand: the rail, the heading and
/// the lead whenever the answers or the screen move, and the content
/// whenever the screen moves or the page comes back into view.
pub(super) fn rebuild(
    (shown, wizard, draft, session): (ShownSurface, Res<Wizard>, Res<Draft>, Res<Session>),
    (host, mut editing): (Res<Host>, ResMut<EditSession>),
    mut was_shown: Local<bool>,
    mut parts: Parts,
    mut commands: Commands,
) {
    let is_shown = stands(&shown);
    let is_back = is_shown && !*was_shown;
    *was_shown = is_shown;
    if !is_shown || !(is_back || wizard.is_changed() || draft.is_changed()) {
        return;
    }
    let asked = steps::asked(&draft.answers::<SetupAnswers>());
    let screen = screen_of(*wizard);
    for mut framed in &mut parts.asking {
        Framed::retitle(&mut framed, screen.section);
    }
    for rail in &parts.rails {
        fill_rail(&mut commands, rail, &asked, screen.section);
    }
    let line = progress(*wizard, &asked);
    for mut said in &mut parts.progress {
        said.set_if_neq(Said(line.clone()));
    }
    for mut said in &mut parts.titles {
        said.set_if_neq(Said(Line::styled(screen.title, BOLD)));
    }
    for mut lead in &mut parts.leads {
        if lead.text != screen.lead {
            screen.lead.clone_into(&mut lead.text);
        }
    }
    if let Some(content) = host.0
        && (is_back || wizard.is_changed())
    {
        // The screen before's form goes with it; the screen's own opens next.
        if editing.is_stepped() {
            editing.close();
        }
        commands.entity(content).despawn_related::<Children>();
        match *wizard {
            Wizard::Welcome => welcome::spawn(&mut commands, content, !session.is_empty()),
            Wizard::Check => check::spawn(&mut commands, content),
            Wizard::Finish => super::finish::spawn(&mut commands, content),
            Wizard::Question(_) | Wizard::Changing(_) => {}
        }
    }
}

/// The rail: each section asked and the check's, the one on show marked,
/// those before it ticked and those after numbered.
fn fill_rail(commands: &mut Commands, rail: Entity, asked: &[&steps::Step], on_show: &str) {
    let mut sections = steps::sections(asked);
    sections.push(CHECK.section);
    // The finish follows every section, so each is ticked.
    let current = if on_show == FINISH.section {
        Some(sections.len())
    } else {
        sections.iter().position(|section| *section == on_show)
    };
    commands.entity(rail).despawn_related::<Children>();
    for (at, section) in sections.into_iter().enumerate() {
        let (mark, style) = match current {
            Some(current) if at < current => ("✓".to_owned(), Style::new()),
            Some(current) if at == current => ("●".to_owned(), BOLD),
            _ => (
                (at + 1).to_string(),
                Style::new().add_modifier(Modifier::DIM),
            ),
        };
        let line = Line::styled(format!("{mark} {section}"), style);
        commands.spawn((words(line), ChildOf(rail)));
    }
}

/// "question n of m" over a bar filled as far, for a question.
fn progress(wizard: Wizard, asked: &[&steps::Step]) -> Line<'static> {
    // A blank row is drawn over what it last said; an empty one is not.
    let Some(place) = wizard
        .step()
        .and_then(|step| steps::around(asked, step.slug))
    else {
        return Line::from(" ");
    };
    let filled = PROGRESS_COLS * place.place / place.count.max(1);
    let bar = format!(
        "{}{}",
        "━".repeat(filled),
        "─".repeat(PROGRESS_COLS - filled)
    );
    Line::from(format!(
        "question {} of {}  {bar}",
        place.place, place.count
    ))
}

/// The width a paragraph was last wrapped to.
#[derive(Component, Debug, PartialEq, Eq)]
struct Wrapped(u16);

/// Rewraps a paragraph as it, its width or the theme moves.
fn wrap_paragraphs(
    theme: Res<Theme>,
    paragraphs: Query<(Entity, Ref<Paragraph>, &ComputedNode, Option<&Wrapped>)>,
    mut commands: Commands,
) {
    for (entity, paragraph, node, wrapped) in &paragraphs {
        let width = layout::node_cols(node);
        let is_drawn = wrapped == Some(&Wrapped(width)) && !paragraph.is_changed();
        if width == 0 || (is_drawn && !theme.is_changed()) {
            continue;
        }
        commands
            .entity(entity)
            .insert(Wrapped(width))
            .despawn_related::<Children>();
        for line in layout::wrapped(&paragraph.text, width, "") {
            let row = commands.spawn((text(), fixed(1.0), ChildOf(entity))).id();
            say(
                &mut commands,
                row,
                Line::styled(line, paragraph.style),
                &theme,
            );
        }
    }
}
