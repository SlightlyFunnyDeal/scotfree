//! A pick of a few offers drawn as a column of radio options, every offer
//! on show at once, in a form asked a step at a time.
//!
//! The group holds the field's [`Select`], which the form fills as it fills
//! any select and which the group reports its pick through, so the item
//! learns of it as it learns of a select's. The upstream group and options
//! move the pick, by the arrows and by a click; each option is a text node
//! the form paints, as a flag's box is, so both skins draw it.

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{Changed, Commands, Component, Entity, Has, On, Query, Res, With};
use bevy_input_focus::InputFocus;
use bevy_input_focus::tab_navigation::TabIndex;
use bevy_ui::{FlexDirection, Node};
use plurimus::bevy_ui_widgets::{RadioButton, RadioGroup};
use plurimus::ratatui_core::text::Line;
use plurimus::ui::{Checked, ValueChange};
use plurimus::widget::UiArea;

use super::build::FormField;
use super::domain::{FieldKind, FieldSpec};
use super::select::{PickChanged, Select};
use crate::client::forms::offers::offered;
use crate::client::setup::steps::FEW_OFFERS;
use crate::tui::layout::{fixed, placed};
use crate::tui::theme::{Theme, say, text};

/// The option a radio stands for; `None` is the one that empties the field.
/// What it says, and what it last drew: whether checked, and whether held.
#[derive(Component)]
#[require(UiArea = placed())]
pub(super) struct Choice {
    at: Option<usize>,
    label: String,
    drawn: Option<(bool, bool)>,
}

const MARKS: [&str; 2] = ["( ) ", "(•) "];

/// The rows `spec` is drawn in as a column: one an option, the blank's
/// last; none where it is not a pick of so few.
#[must_use]
pub fn rows(spec: &FieldSpec) -> Option<u16> {
    let FieldKind::Choice(vocabulary) = spec.kind else {
        return None;
    };
    let count = vocabulary.offers().len() + usize::from(!spec.is_required());
    (count <= FEW_OFFERS).then_some(count as u16)
}

/// Spawns `spec`'s column in `cell`; its options are drawn once the form
/// fills its select.
pub fn spawn(commands: &mut Commands, cell: Entity, spec: FieldSpec) {
    let FieldKind::Choice(vocabulary) = spec.kind else {
        return;
    };
    let select = Select::new(spec.kind, offered(&spec, vocabulary.offers(), None));
    let node = Node {
        flex_direction: FlexDirection::Column,
        ..fixed(f32::from(rows(&spec).unwrap_or(1)))
    };
    commands
        .spawn((
            RadioGroup,
            TabIndex(0),
            placed(),
            select,
            FormField { spec },
            node,
            ChildOf(cell),
        ))
        .observe(pick);
}

/// A column whose select moved draws its options again where they
/// changed, and marks the one held.
pub fn sync_choices(
    mut groups: Query<(Entity, &Select, Option<&Children>), (Changed<Select>, With<RadioGroup>)>,
    options: Query<&Choice>,
    mut commands: Commands,
) {
    for (group, select, children) in &mut groups {
        let (offers, blank) = select.offered();
        let wanted: Vec<_> = (0..offers.len())
            .map(Some)
            .chain(blank.map(|_| None))
            .collect();
        let drawn: Vec<_> = children
            .into_iter()
            .flatten()
            .filter_map(|&child| options.get(child).ok().map(|choice| (child, choice.at)))
            .collect();
        let is_same = drawn.iter().map(|(_, at)| *at).eq(wanted.iter().copied());
        if !is_same {
            for (child, _) in &drawn {
                commands.entity(*child).despawn();
            }
            for &at in &wanted {
                let label = at.map_or(blank.unwrap_or_default(), |at| offers[at].label.as_str());
                let choice = Choice {
                    at,
                    label: label.to_owned(),
                    drawn: None,
                };
                let option = (RadioButton, choice, text(), fixed(1.0));
                let mut spawned = commands.spawn((option, ChildOf(group)));
                if at == select.chosen() {
                    spawned.insert(Checked);
                }
            }
            continue;
        }
        for (child, at) in drawn {
            let mut option = commands.entity(child);
            if at == select.chosen() {
                option.insert(Checked);
            } else {
                option.remove::<Checked>();
            }
        }
    }
}

/// An option picked, by the arrows or a click, is the select's pick.
fn pick(
    change: On<ValueChange<Entity>>,
    mut groups: Query<&mut Select>,
    options: Query<&Choice>,
    mut commands: Commands,
) {
    let (Ok(mut select), Ok(choice)) = (groups.get_mut(change.source), options.get(change.value))
    else {
        return;
    };
    let value = select.choose(choice.at);
    commands.trigger(PickChanged {
        entity: change.source,
        value,
    });
}

/// Each option's mark and words, in the focused style on the one checked
/// while its group holds the keyboard - or on the first, where none is.
pub fn paint(
    theme: Res<Theme>,
    focus: Res<InputFocus>,
    groups: Query<(Entity, &Children), With<RadioGroup>>,
    mut options: Query<(&mut Choice, Has<Checked>)>,
    mut commands: Commands,
) {
    for (group, children) in &groups {
        let is_focused = focus.get() == Some(group);
        let any_checked = children
            .iter()
            .any(|&child| options.get(child).is_ok_and(|(_, is_checked)| is_checked));
        for (place, &child) in children.iter().enumerate() {
            let Ok((mut choice, is_checked)) = options.get_mut(child) else {
                continue;
            };
            let is_held = is_focused && (is_checked || (!any_checked && place == 0));
            let state = (is_checked, is_held);
            if choice.drawn == Some(state) && !theme.is_changed() {
                continue;
            }
            choice.drawn = Some(state);
            let words = format!("{}{}", MARKS[usize::from(is_checked)], choice.label);
            say(
                &mut commands,
                child,
                Line::styled(words, theme.held(is_held)),
                &theme,
            );
        }
    }
}
