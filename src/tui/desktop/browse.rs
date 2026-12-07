//! The file picker in the window. plurimus's picker steps its list as it
//! does in the terminal; the window gives the list a node in the picker's
//! grid, under the prompt and the field, for the row skin.

use bevy_app::App;
use bevy_ecs::prelude::{Add, Commands, On, Query};
use bevy_ui::Node;
use plurimus::widgets::file_picker;

use crate::tui::documents::under_the_field;

pub fn plugin(app: &mut App) {
    app.add_observer(place_the_list);
}

/// The list on the rows under the prompt and the field, across both of
/// the picker's columns.
fn place_the_list(
    added: On<Add<file_picker::Parts>>,
    pickers: Query<&file_picker::Parts>,
    mut commands: Commands,
) {
    let Ok(parts) = pickers.get(added.entity) else {
        return;
    };
    let cell = under_the_field();
    commands
        .entity(parts.list)
        .entry::<Node>()
        .or_default()
        .and_modify(move |mut node| {
            node.grid_row = cell.grid_row;
            node.grid_column = cell.grid_column;
        });
}

#[cfg(test)]
mod tests {
    use bevy_ecs::hierarchy::Children;
    use bevy_ecs::prelude::Entity;
    use plurimus::bevy_ui_widgets::TextInput as Input;
    use plurimus::ratatui_core::layout::Rect;
    use plurimus::ui::ComputedWidgetArea;

    use super::*;
    use crate::tui::layout::cells_of;
    use crate::tui::picker::PROMPT;
    use crate::tui::support::{Headless, SIZE, headless_app_at, is_browsing, scratch_workspace};

    /// The window skin over a shell launched on a directory, which opens
    /// the picker.
    fn browsing() -> Headless {
        let mut app = headless_app_at(scratch_workspace(""), SIZE);
        app.add_plugins((plugin, super::super::widgets::plugin));
        app.update();
        app.update();
        assert!(is_browsing(&app));
        app
    }

    fn parts(app: &mut Headless) -> (Entity, file_picker::Parts) {
        let world = app.world_mut();
        world
            .query::<(Entity, &file_picker::Parts)>()
            .single(world)
            .map(|(picker, parts)| (picker, *parts))
            .expect("one picker is open")
    }

    fn area(app: &Headless, entity: Entity) -> Rect {
        app.world()
            .get::<ComputedWidgetArea>(entity)
            .map_or_else(|| panic!("{entity} has no area"), |area| area.0)
    }

    #[test]
    fn the_grid_lays_the_prompt_the_field_and_the_list_out() {
        let mut app = browsing();
        let (picker, parts) = parts(&mut app);
        let whole = area(&app, picker);
        let field = area(&app, parts.field);
        let list = area(&app, parts.list);
        assert!(!whole.is_empty(), "{whole:?}");
        let words = cells_of(PROMPT);
        assert_eq!(
            (field.x, field.y, field.height, field.right()),
            (whole.x + words, whole.y, 1, whole.right()),
            "the field the rest of the first row, after the prompt's words"
        );
        assert_eq!(
            (list.x, list.y, list.width, list.height),
            (whole.x, whole.y + 1, whole.width, whole.height - 1)
        );
        let world = app.world();
        assert!(
            world.entity(parts.field).contains::<Input>(),
            "the field is upstream's, which bevy edits and draws"
        );
        let rows = world.get::<Children>(parts.list).expect("rows");
        assert!(rows.len() > 1);
        assert!(rows.iter().all(|&row| world.entity(row).contains::<Node>()));
    }
}
