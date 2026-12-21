//! A domain's form as a tree: one row per field down a column, each row a
//! label beside whatever its field kind edits the value with, and the
//! buttons that apply or discard the item.

use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity};
use bevy_ui::widget::Text;
use bevy_ui::{FlexDirection, Node, Overflow, PositionType, Val};
use plurimus::bevy_text::TextLayout;
use plurimus::bevy_ui_widgets::ScrollArea;
use plurimus::ratatui_core::text::Line;
use plurimus::widgets::button;

use super::domain::{FieldSpec, Ops};
use super::form::{handle_button, handle_form_key};
use super::group::Dependent;
use super::{choices, field};
use crate::client::forms::heading;
use crate::client::forms::lists::gate_of;
use crate::tui::grid;
use crate::tui::layout::{
    Emphasis, button_node, fixed, growing, placed, rule, scrollbar, sized, spawn_button_row,
};
use crate::tui::overlay::{self, Centred};
use crate::tui::scope::KeyScope;
use crate::tui::theme::text;

/// The form over one item of a domain.
#[derive(Component)]
pub struct EditForm {
    pub ops: Ops,
}

/// A widget editing the item's field `spec`. Its form is the one it sits
/// in.
#[derive(Component, Clone, Copy)]
#[require(KeyScope = KeyScope::Plain)]
pub struct FormField {
    pub spec: FieldSpec,
}

/// The two actions at the foot of a form.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
#[require(KeyScope = KeyScope::Plain)]
pub enum FormButton {
    Discard,
    Apply,
}

/// Columns a form takes, frame included: beside the longest label, a
/// trigger's longest sentence with a pick of 15 in it.
pub const FORM_COLS: u16 = 69;

/// Cells kept after the longest label: a gap, the issue mark, a gap.
const LABEL_MARGIN: u16 = 3;

/// Rows a form keeps for its help, between the rules of its foot.
const HELP_ROWS: u16 = 3;

/// Rows the foot takes beside the help: a rule either side, the buttons.
const FOOT_ROWS: u16 = 3;

/// Columns a form's frame takes of its width: a border and a blank cell
/// each side.
const FRAME_COLS: u16 = 4;

/// Cells a wrapped row may leave unused where a word would not fit.
const WRAP_SLACK: usize = 10;

/// Whether every field of `ops` says what it means in the rows a form
/// keeps for that; help is ASCII, so bytes are cells.
pub const fn help_fits(fields: &[FieldSpec]) -> bool {
    let room = ((FORM_COLS - FRAME_COLS) as usize - WRAP_SLACK) * HELP_ROWS as usize;
    let mut at = 0;
    while at < fields.len() {
        let spec = fields[at];
        if spec.help.is_empty() || spec.help.len() > room {
            return false;
        }
        at += 1;
    }
    true
}

/// The box a form is centred in, as tall as its foot until its rows on
/// show are counted.
pub fn centred() -> (Node, Centred) {
    let (mut node, centred) = overlay::centred(FORM_COLS, BELOW_FIELDS);
    let inset = Val::Em(f32::from(FRAME_COLS / 2));
    node.padding.left = inset;
    node.padding.right = inset;
    (node, centred)
}

/// Rows a form takes inside its frame below its fields: help and foot.
pub(super) const BELOW_FIELDS: u16 = HELP_ROWS + FOOT_ROWS;

/// The rows the least form takes standing over its page: one field over
/// its foot, inside its frame.
pub const SHORTEST_FORM_ROWS: u16 = BELOW_FIELDS + 1 + overlay::CHROME;

/// The column a form's field rows scroll in, over its foot.
#[derive(Component)]
pub struct FormFields;

/// Where a form's bar stands: on the frame's right edge, level with the
/// field column.
fn bar_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        top: Val::Rem(1.0),
        bottom: Val::Rem(f32::from(BELOW_FIELDS + 1)),
        right: Val::ZERO,
        ..scrollbar::column()
    }
}

/// What is drawn before the label of a field in a table a tick stands
/// for, ruling the table's rows under the tick; a cell in from the form's
/// own border, which it would otherwise run into.
const GUTTER: &str = " │ ";
const GUTTER_COLS: u16 = 3;

fn gutter_cols(fields: &[FieldSpec], spec: &FieldSpec) -> u16 {
    gate_of(fields, spec.key).map_or(0, |_| GUTTER_COLS)
}

/// The column every label of `fields` fits in, behind its gutter where it
/// has one. Labels are ASCII, so bytes are cells.
fn label_cols(fields: &[FieldSpec]) -> u16 {
    let cols = fields
        .iter()
        .map(|spec| spec.label.len() as u16 + gutter_cols(fields, spec));
    cols.max().unwrap_or(0).saturating_add(LABEL_MARGIN)
}

/// A field's label, which says so where the draft holds an issue against
/// the field.
#[derive(Component, Clone, Copy)]
pub struct FieldLabel {
    pub spec: FieldSpec,
    /// Whether the label is drawn marked, so it is redrawn only when that
    /// moves.
    pub is_marked: bool,
}

/// Where a form says what its focused field means.
#[derive(Component)]
pub struct HelpFoot;

/// A line said in the theme's ink - a form's heading or gutter, a page's
/// title - and said again as it or the ink changes.
#[derive(Component, Debug, PartialEq)]
pub struct Said(pub Line<'static>);

/// The node a stepped form is drawn in, filling what its page leaves it.
pub fn stepped() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        ..growing()
    }
}

/// Makes `form` the form over `ops`: a row per field, and the buttons that
/// apply or discard the item. A form asked a step at a time lays out a
/// pick of a few offers as a column.
pub fn spawn_form(commands: &mut Commands, form: Entity, ops: Ops, is_stepped: bool) {
    let label_cols = label_cols(ops.fields);
    commands
        .entity(form)
        .insert(EditForm { ops })
        .observe(handle_form_key);
    let column = commands
        .spawn((
            FormFields,
            ScrollArea,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 1.0,
                overflow: Overflow::scroll_y(),
                ..growing()
            },
            ChildOf(form),
        ))
        .id();
    let bar = commands.spawn((bar_node(), ChildOf(form))).id();
    scrollbar::scroll_bar(commands, bar, column);
    let mut before = None;
    for &spec in ops.fields {
        if let Some(heading) = heading(before, spec.group) {
            spawn_heading(commands, column, heading);
        }
        before = spec.group;
        let gutter = gutter_cols(ops.fields, &spec);
        let (row, cell) = spawn_row(commands, column, spec, gutter, label_cols - gutter);
        if !(is_stepped && choices::spawn(commands, row, cell, spec)) {
            field::spawn_field(commands, cell, spec);
        }
        if let Some(dependent) = Dependent::of(ops.fields, &spec) {
            commands.entity(row).insert(dependent);
        }
    }
    commands.spawn((rule(), ChildOf(form)));
    commands.spawn((
        HelpFoot,
        fixed(f32::from(HELP_ROWS)),
        Text::default(),
        TextLayout::default(),
        ChildOf(form),
    ));
    commands.spawn((rule(), ChildOf(form)));
    spawn_buttons(commands, form, ops.actions);
}

/// A row naming the group of the fields below it, which takes no focus.
fn spawn_heading(commands: &mut Commands, column: Entity, heading: &'static str) {
    let said = Said(Line::styled(heading, grid::HEADING));
    commands.spawn((said, text(), fixed(1.0), ChildOf(column)));
}

/// One field of a form: its label in `label_cols` behind a gutter of
/// `gutter` cells, and the cell its widget is spawned in.
fn spawn_row(
    commands: &mut Commands,
    column: Entity,
    spec: FieldSpec,
    gutter: u16,
    label_cols: u16,
) -> (Entity, Entity) {
    let row = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                ..fixed(1.0)
            },
            ChildOf(column),
        ))
        .id();
    if gutter > 0 {
        let said = Said(Line::from(GUTTER));
        commands.spawn((said, text(), sized(f32::from(gutter), 1.0), ChildOf(row)));
    }
    commands.spawn((
        FieldLabel {
            spec,
            is_marked: false,
        },
        text(),
        sized(f32::from(label_cols), 1.0),
        ChildOf(row),
    ));
    let value = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                min_width: Val::ZERO,
                ..growing()
            },
            ChildOf(row),
        ))
        .id();
    (row, value)
}

/// The buttons at the form's foot; an action with no words is not
/// offered.
fn spawn_buttons(commands: &mut Commands, form: Entity, actions: [&'static str; 2]) {
    let row = spawn_button_row(commands, form);
    for (which, label) in [FormButton::Discard, FormButton::Apply]
        .into_iter()
        .zip(actions)
        .filter(|(_, label)| !label.is_empty())
    {
        let mut spawned = commands.spawn((
            button(label),
            which,
            button_node(label),
            placed(),
            ChildOf(row),
        ));
        spawned.observe(handle_button);
        if which == FormButton::Apply {
            spawned.insert(Emphasis::Primary);
        }
    }
}
