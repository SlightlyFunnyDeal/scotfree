//! The file picker's parts, dressed alike in both skins: a grid of the
//! prompt said as text and upstream's text input beside it, over the list
//! and the words an empty listing says in its place. Only the list stays a
//! cell widget the picker places; the rest are nodes plurimus draws on a
//! terminal's cells and bevy in a window. The field keeps Left, Right,
//! Home and End for its caret, so the picker climbs on a chord that passes
//! it.

use bevy_app::{App, Update};
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy_ecs::prelude::{
    Add, Commands, Entity, Insert, IntoScheduleConfigs, On, Query, Remove, Res, With,
};
use bevy_input::keyboard::Key;
use bevy_ui::widget::Text;
use bevy_ui::{Display, GridPlacement, GridTrack, Node, Overflow};
use plurimus::bevy_camera::visibility::Visibility;
use plurimus::bevy_text::EditableText;
use plurimus::bevy_ui_widgets::TextInput as FieldInput;
use plurimus::text::{TextField as CellField, TextInput};
use plurimus::ui::keys::KeyBinding;
use plurimus::widget::{Hidden, Propagate, UiArea, UiWidget};
use plurimus::widgets::file_picker;

use crate::tui::layout::growing;
use crate::tui::overlay;
use crate::tui::theme::{Repainted, Theme, say, text};

pub(super) fn plugin(app: &mut App) {
    app.add_observer(dress_the_parts);
    app.add_systems(
        Update,
        // Before a picker closed this frame is despawned under its words.
        say_the_parts.in_set(Repainted).before(overlay::Settles),
    );
    app.add_observer(hide_the_empty_words);
    app.add_observer(show_the_empty_words);
}

/// The picker's own keys, with the parent on Alt+Up as a file manager's:
/// the field keeps Left and Right for its caret, where the picker climbs.
/// Bindings are scanned first to last, so the chord comes before plain Up.
pub(super) fn picker_keys() -> file_picker::Keys {
    let mut keys = file_picker::Keys::default();
    let parent = (
        KeyBinding::new(Key::ArrowUp).with_alt(),
        file_picker::Action::Parent,
    );
    keys.0.insert(0, parent);
    keys
}

/// The picker as a grid: the prompt as wide as its words and the field the
/// rest of the first row, the list and its empty words on the rows under.
pub(super) fn picker_grid() -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: vec![GridTrack::auto(), GridTrack::flex(1.0)],
        grid_template_rows: vec![GridTrack::rem(1.0), GridTrack::flex(1.0)],
        ..growing()
    }
}

/// The rows under the prompt and the field, across both columns: where the
/// list stands, and its empty words over it.
pub(crate) fn under_the_field() -> Node {
    in_grid(2, 1, 2)
}

/// The cell of the grid on `row` from `column`, across `span` columns.
fn in_grid(row: i16, column: i16, span: u16) -> Node {
    Node {
        grid_row: GridPlacement::start(row),
        grid_column: GridPlacement::start_span(column, span),
        ..Node::default()
    }
}

/// Each part but the list becomes a node in the picker's grid, laid out by
/// it rather than placed by the picker: the prompt and the empty words as
/// text, the field as upstream's input holding what the cell field was
/// opened on; the empty words start hidden, as the picker spawns them. A
/// picker taken down as it opens has no parts left to dress.
fn dress_the_parts(
    added: On<Add<file_picker::Parts>>,
    pickers: Query<&file_picker::Parts>,
    engines: Query<&TextInput>,
    mut commands: Commands,
) {
    let Ok(parts) = pickers.get(added.entity) else {
        return;
    };
    let opened = engines
        .get(parts.field)
        .map(|engine| engine.value().to_owned())
        .unwrap_or_default();
    commands
        .entity(parts.prompt)
        .try_remove::<(UiWidget, UiArea)>()
        .try_insert((text(), in_grid(1, 1, 1)));
    let field = Node {
        overflow: Overflow::clip(),
        ..in_grid(1, 2, 1)
    };
    commands
        .entity(parts.field)
        .try_remove::<(CellField, UiWidget, UiArea)>()
        .try_insert((FieldInput, EditableText::new(opened), field));
    commands
        .entity(parts.placeholder)
        .try_remove::<(UiWidget, UiArea)>()
        .try_insert((text(), under_the_field(), Visibility::Hidden));
}

/// Says the prompt and the empty words again as the theme or the look moves.
fn say_the_parts(
    theme: Res<Theme>,
    pickers: Query<(Ref<file_picker::Parts>, Ref<file_picker::Look>)>,
    dressed: Query<(), With<Text>>,
    mut commands: Commands,
) {
    for (parts, look) in &pickers {
        let is_moved = theme.is_changed() || look.is_changed() || parts.is_added();
        if !is_moved || !dressed.contains(parts.prompt) {
            continue;
        }
        say(&mut commands, parts.prompt, look.prompt.clone(), &theme);
        let empty = look.no_match.clone().style(theme.dimmed());
        say(&mut commands, parts.placeholder, empty, &theme);
    }
}

/// The empty words follow the picker's hiding of them: plurimus mirrors
/// `Hidden` only onto what has no visibility of its own, and a text node has.
fn hide_the_empty_words(
    hidden: On<Insert<Propagate<Hidden>>>,
    mut placeholders: Query<&mut Visibility, With<file_picker::Placeholder>>,
) {
    show(&mut placeholders, hidden.entity, Visibility::Hidden);
}

fn show_the_empty_words(
    shown: On<Remove<Propagate<Hidden>>>,
    mut placeholders: Query<&mut Visibility, With<file_picker::Placeholder>>,
) {
    show(&mut placeholders, shown.entity, Visibility::Inherited);
}

fn show(
    placeholders: &mut Query<&mut Visibility, With<file_picker::Placeholder>>,
    placeholder: Entity,
    wanted: Visibility,
) {
    if let Ok(mut visibility) = placeholders.get_mut(placeholder) {
        visibility.set_if_neq(wanted);
    }
}
