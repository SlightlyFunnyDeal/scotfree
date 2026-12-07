//! A form's fields scroll in a column over its foot: the form stands as
//! tall as the rows on show, the body capping it, and the keyboard's row
//! is kept in view.

use bevy_app::{App, Update};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{Changed, Entity, IntoScheduleConfigs, Query, Ref, Res, With};
use bevy_input_focus::InputFocus;
use bevy_ui::{ComputedNode, Display, Node, ScrollPosition};

use super::build::{BELOW_FIELDS, FormFields};
use super::group::{self, Dependent};
use crate::tui::layout;
use crate::tui::overlay::{self, Centred};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            fit_forms
                .after(group::place_dependents)
                .in_set(super::EditSystems::Place),
            reveal_focused,
        ),
    );
}

/// Each form stands as tall as its rows on show over its foot.
fn fit_forms(
    moved: Query<(), (Changed<Node>, With<Dependent>)>,
    columns: Query<(Ref<FormFields>, &ChildOf, &Children)>,
    rows: Query<&Node>,
    mut boxes: Query<&mut Centred>,
) {
    let is_moved = !moved.is_empty();
    for (column, form, held) in &columns {
        if !is_moved && !column.is_added() {
            continue;
        }
        let shown = held.iter().filter(|&&row| is_shown(&rows, row)).count();
        let Ok(mut centred) = boxes.get_mut(form.parent()) else {
            continue;
        };
        let shown = u16::try_from(shown).unwrap_or(u16::MAX);
        overlay::hold(&mut centred, shown.saturating_add(BELOW_FIELDS));
    }
}

/// Whether `row` of a form's fields is on show.
fn is_shown(rows: &Query<&Node>, row: Entity) -> bool {
    rows.get(row)
        .is_ok_and(|node| node.display != Display::None)
}

/// Scrolls a form's fields by the least that shows the row holding the
/// keyboard. Every row is a rem tall, so a row's place is the rows on show
/// above it: a rect cannot say where a row scrolled above the screen is.
fn reveal_focused(
    focus: Res<InputFocus>,
    parents: Query<&ChildOf>,
    nodes: Query<&Node>,
    mut columns: Query<(&ComputedNode, &Children, &mut ScrollPosition), With<FormFields>>,
) {
    if !focus.is_changed() {
        return;
    }
    let Some(widget) = focus.get() else {
        return;
    };
    let mut held = std::iter::once(widget).chain(parents.iter_ancestors(widget));
    let Some((row, column)) = held.find_map(|entity| {
        let column = parents.get(entity).ok()?.parent();
        columns.contains(column).then_some((entity, column))
    }) else {
        return;
    };
    let Ok((view, rows, mut scroll)) = columns.get_mut(column) else {
        return;
    };
    let above = rows
        .iter()
        .take_while(|&&each| each != row)
        .filter(|&&each| is_shown(&nodes, each))
        .count();
    let rem = view.rem_size.0;
    let (top, height) = (above as f32, f32::from(layout::node_rows(view)));
    let offset = scroll.0.y / rem;
    if top < offset {
        scroll.0.y = top * rem;
    } else if top + 1.0 > offset + height {
        scroll.0.y = (top + 1.0 - height) * rem;
    }
}
