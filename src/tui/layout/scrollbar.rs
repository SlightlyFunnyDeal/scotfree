//! The bar beside what bevy's layout scrolls - a grid's rows, a form's
//! fields: bevy's scrollbar, its thumb dragged in either skin, shown only
//! while something is scrolled out of view.

use bevy_app::{App, Update};
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{Commands, Entity, IntoScheduleConfigs, Query, Res, With, Without};
use bevy_ui::{BackgroundColor, ComputedNode, FlexDirection, Node, Val};
use plurimus::bevy_camera::visibility::Visibility;
use plurimus::bevy_ui_widgets::{ControlOrientation, Scrollbar, ScrollbarThumb};

use super::SCROLL_BAR_COLS;
use crate::tui::theme::{Repainted, Theme, paper};

/// The shortest the thumb is drawn, in a cell's pixels in a terminal.
const MIN_THUMB: f32 = 1.0;

/// How far past its box a target's content must reach, in pixels, before
/// anything counts as scrolled out of view.
const OVERFLOW_SLACK: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, paint_bars.in_set(Repainted));
}

/// The column a bar stands in: one cell wide, kept beside what it scrolls
/// whether or not the bar is shown.
#[must_use]
pub fn column() -> Node {
    Node {
        width: Val::Em(f32::from(SCROLL_BAR_COLS)),
        flex_shrink: 0.0,
        flex_direction: FlexDirection::Column,
        ..Node::default()
    }
}

/// Makes `bar` the scrollbar of `target`, holding its thumb.
pub fn scroll_bar(commands: &mut Commands, bar: Entity, target: Entity) {
    commands.entity(bar).insert((
        Scrollbar::new(target, ControlOrientation::Vertical, MIN_THUMB),
        BackgroundColor::default(),
        Visibility::Hidden,
    ));
    commands.spawn((ScrollbarThumb::default(), ChildOf(bar)));
}

/// Shows each bar while what it scrolls overflows, its thumb in the
/// theme's dim on a track in its stripe.
fn paint_bars(
    theme: Res<Theme>,
    mut bars: Query<(
        Ref<Scrollbar>,
        &Children,
        &mut Visibility,
        &mut BackgroundColor,
    )>,
    targets: Query<&ComputedNode>,
    mut thumbs: Query<&mut BackgroundColor, (With<ScrollbarThumb>, Without<Scrollbar>)>,
) {
    for (bar, thumbs_held, mut visibility, mut track) in &mut bars {
        let is_overflowing = targets.get(bar.target).is_ok_and(|target| {
            let shown = target.size().y - target.scrollbar_size.y;
            target.content_size().y > shown + OVERFLOW_SLACK
        });
        let wanted = if is_overflowing {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(wanted);
        if !bar.is_added() && !theme.is_changed() {
            continue;
        }
        track.0 = paper(theme.stripe);
        for &held in thumbs_held {
            if let Ok(mut thumb) = thumbs.get_mut(held) {
                thumb.0 = paper(Some(theme.dim));
            }
        }
    }
}
