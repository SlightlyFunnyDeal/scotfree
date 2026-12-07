//! Where a placed widget is: its node's laid-out box in whole cells, read
//! from bevy's layout as the terminal skin reads it from plurimus's, so that
//! what measures itself by its area measures the same in a window.

use bevy_app::{App, PostUpdate};
use bevy_ecs::prelude::{Changed, Has, IntoScheduleConfigs, Or, Query};
use bevy_math::Vec2;
use bevy_ui::{ComputedNode, UiGlobalTransform};
use plurimus::ratatui_core::layout::Rect;
use plurimus::render::CameraViewports;
use plurimus::ui::ComputedWidgetArea;
use plurimus::ui::node::node_cell_rects;
use plurimus::widget::{ComputedUiCamera, Hidden, UiArea};

use super::CELL;
use crate::tui::layout;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, place_widgets.in_set(layout::Placed));
}

type Moved = Or<(Changed<ComputedNode>, Changed<UiGlobalTransform>)>;

/// Places each widget at its node's box in logical pixels over the cell,
/// against the camera its cells draw through: a node's own camera here is
/// the window's, which has no cells.
fn place_widgets(
    cameras: CameraViewports,
    mut widgets: Query<
        (
            (&ComputedNode, &UiGlobalTransform),
            (&ComputedUiCamera, Has<Hidden>),
            (&mut UiArea, Option<&mut ComputedWidgetArea>),
        ),
        Moved,
    >,
) {
    for ((computed, transform), (camera, is_hidden), (area, held)) in &mut widgets {
        let Some(viewport) = cameras.of(camera.0) else {
            continue;
        };
        let rect = widget_cells(computed, transform, viewport, CELL);
        layout::write_place(layout::place(rect, viewport, is_hidden), area, held);
    }
}

/// A node's box in screen cells, `cell` logical pixels each: bevy lays
/// the window out in physical pixels, so the cell is scaled to them.
fn widget_cells(
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    viewport: Rect,
    cell: Vec2,
) -> Rect {
    let physical = cell / computed.inverse_scale_factor();
    node_cell_rects(computed, transform, None, viewport, physical)
        .map_or(Rect::ZERO, |rects| rects.rect)
}

#[cfg(test)]
mod tests {
    use bevy_math::Affine2;

    use super::*;

    const VIEWPORT: Rect = Rect::new(0, 0, 40, 10);

    /// A node laid out at `scale`: `size` cells across and down at
    /// `corner`, in the physical pixels bevy lays a window out in.
    fn laid_out(corner: Vec2, size: Vec2, scale: f32) -> (ComputedNode, UiGlobalTransform) {
        let physical = CELL * scale;
        let computed = ComputedNode {
            size: size * physical,
            inverse_scale_factor: scale.recip(),
            ..ComputedNode::default()
        };
        let centre = (corner + size / 2.0) * physical;
        (
            computed,
            UiGlobalTransform::from(Affine2::from_translation(centre)),
        )
    }

    #[test]
    fn a_node_lands_on_the_same_cells_at_any_scale() {
        for scale in [1.0, 1.5, 2.0] {
            let (computed, transform) = laid_out(Vec2::new(3.0, 2.0), Vec2::new(10.0, 4.0), scale);
            let cells = widget_cells(&computed, &transform, VIEWPORT, CELL);
            assert_eq!(cells, Rect::new(3, 2, 10, 4), "at {scale}");
        }
    }
}
