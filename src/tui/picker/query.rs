//! The picker's query row: the text typed, the keys that edit it, a paste,
//! and the line it is drawn as.

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::prelude::{Bundle, Commands, Component, Entity, On, Query, Ref, Res, ResMut, With};
use bevy_input_focus::FocusedInput;
use plurimus::input::PasteMessage;
use plurimus::ratatui_core::text::{Line, Span};
use plurimus::text::{TextInput, TextInputAction, TextInputKeys};

use super::Picking;
use crate::tui::layout::fixed;
use crate::tui::theme::{Theme, say, text};

pub const PROMPT: &str = "> ";
const CARET: &str = "█";

/// The query row: the text typed, held by a field that never takes the
/// keyboard.
#[derive(Component)]
pub(super) struct Field;

/// The query row as it opens, `query` already typed.
pub(super) fn field(query: String) -> impl Bundle {
    (
        Field,
        TextInput::new(query),
        query_keys(),
        fixed(1.0),
        text(),
    )
}

/// The query's keys without the selecting ones: the query row draws no
/// selection.
fn query_keys() -> TextInputKeys {
    let mut keys = TextInputKeys::default();
    keys.0.retain(|(_, action)| {
        !matches!(
            action,
            TextInputAction::SelectLeft
                | TextInputAction::SelectRight
                | TextInputAction::SelectWordLeft
                | TextInputAction::SelectWordRight
                | TextInputAction::SelectHome
                | TextInputAction::SelectEnd
                | TextInputAction::SelectAll
        )
    });
    keys
}

/// Takes the field's text as the query where it differs, leaving the
/// picker unchanged where it does not.
pub(super) fn follow(picking: &mut ResMut<Picking>, field: &TextInput) {
    if field.value() != picking.query {
        field.value().clone_into(&mut picking.query);
        picking.is_stale = true;
    }
}

/// A paste goes into the query, whose field never holds the keyboard.
pub(super) fn handle_paste(
    mut paste: On<FocusedInput<PasteMessage>>,
    mut fields: Query<&mut TextInput, With<Field>>,
    mut picking: ResMut<Picking>,
) {
    let Ok(mut field) = fields.single_mut() else {
        return;
    };
    paste.propagate(false);
    field.paste(&paste.input.0);
    follow(&mut picking, &field);
}

/// Says the query row again as its text or its caret moves. The row says
/// the same line twice: as a paragraph for the terminal, where the
/// covering frame clears what bevy's text would draw beneath it, and as
/// that text for the window.
pub(super) fn draw_query(
    theme: Res<Theme>,
    fields: Query<(Entity, Ref<TextInput>), With<Field>>,
    mut commands: Commands,
) {
    for (field, input) in &fields {
        if input.is_changed() || theme.is_changed() {
            say(&mut commands, field, typed(&input, &theme), &theme);
        }
    }
}

/// The prompt, then the query with the caret over the character it stands
/// before, or after the last.
fn typed(input: &TextInput, theme: &Theme) -> Line<'static> {
    let value = input.value();
    let at = value
        .char_indices()
        .nth(input.cursor())
        .map_or(value.len(), |(byte, _)| byte);
    let (before, after) = value.split_at(at);
    let mut after = after.chars();
    let caret = after.next().map_or_else(
        || Span::styled(CARET, theme.accented()),
        |under| Span::styled(under.to_string(), theme.caret()),
    );
    Line::from(vec![
        Span::styled(PROMPT, theme.dimmed()),
        Span::raw(before.to_owned()),
        caret,
        Span::raw(after.as_str().to_owned()),
    ])
}
