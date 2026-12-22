//! The notice that stands in for the frame below the size the shell needs.

use bevy_app::{App, Startup, Update};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::prelude::{Commands, Component, Entity, Query, Res, Resource, With, Without};
use bevy_ui::Node;
use bevy_ui::widget::Text;
use plurimus::bevy_text::TextLayout;
use plurimus::ratatui_core::text::Line;
use plurimus::terminal::TerminalSize;

use super::layout::{self, Root};
use super::theme::{Theme, say};
use super::{edit, tabbar};

/// The smallest terminal anything here is laid out for. What the shell
/// derives it needs only ever raises the minimum above this, never below.
const FLOOR: TerminalSize = TerminalSize::new(128, 32);

/// The smallest terminal the shell lays itself out in: what the tab row
/// and the least form, one field over its foot, need, or the floor where
/// they need less; a taller form scrolls.
/// Derived so that a renamed tab or a domain that gains a field cannot
/// leave it silently stale.
pub(crate) const MIN_SIZE: TerminalSize = TerminalSize::new(
    raised(FLOOR.cols, tabbar::TABS_COLS + tabbar::status::MIN_COLS),
    raised(FLOOR.rows, layout::CHROME_ROWS + edit::SHORTEST_FORM_ROWS),
);

const fn raised(floor: u16, needed: u16) -> u16 {
    if needed > floor { needed } else { floor }
}

/// The line shown in place of the frame below [`MIN_SIZE`]: a node of
/// text, which the window draws as the terminal does, where a window too
/// can be made smaller than the frame, as Android makes one.
#[derive(Component, Debug)]
struct Notice;

/// What the notice says: a terminal's size in cells, unless a skin says
/// it in units of its own.
#[derive(Resource, Debug, PartialEq, Eq)]
pub struct TooSmall(pub String);

impl Default for TooSmall {
    fn default() -> Self {
        Self(format!(
            "terminal too small (minimum {}x{})",
            MIN_SIZE.cols, MIN_SIZE.rows
        ))
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<TooSmall>();
    app.add_systems(Startup, spawn_notice);
    app.add_systems(Update, guard_size);
}

fn spawn_notice(mut commands: Commands) {
    let hidden = Node {
        display: bevy_ui::Display::None,
        ..Node::default()
    };
    // It wraps, since a phone is narrower than the window's words.
    commands.spawn((Notice, hidden, Text::default(), TextLayout::default()));
}

fn fits(size: TerminalSize) -> bool {
    size.cols >= MIN_SIZE.cols && size.rows >= MIN_SIZE.rows
}

fn guard_size(
    size: Res<TerminalSize>,
    (words, theme): (Res<TooSmall>, Res<Theme>),
    mut roots: Query<&mut Node, (With<Root>, Without<Notice>)>,
    mut notices: Query<(Entity, &mut Node), With<Notice>>,
    mut commands: Commands,
) {
    let is_fitting = fits(*size);
    if size.is_changed() {
        for mut root in &mut roots {
            layout::set_display(&mut root, is_fitting);
        }
    }
    for (entity, mut node) in &mut notices {
        if size.is_changed() {
            layout::set_display(&mut node, !is_fitting);
        }
        if words.is_changed() || theme.is_changed() {
            say(&mut commands, entity, Line::raw(words.0.clone()), &theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tui::support::{headless_app, redrawn, said_by};

    #[test]
    fn below_the_minimum_the_notice_stands_in_for_the_frame_and_goes_above_it() {
        let notice = "terminal too small (minimum 128x32)";
        let mut app = headless_app(TerminalSize::new(MIN_SIZE.cols - 1, MIN_SIZE.rows));
        let small = redrawn(&mut app);
        assert!(small.starts_with(notice), "{small}");
        let mut notices = app.world_mut().query_filtered::<Entity, With<Notice>>();
        let entity = notices.single(app.world()).unwrap();
        let said = said_by(app.world(), entity);
        assert!(
            said.starts_with(notice),
            "the window draws text, not a paragraph: {said}"
        );
        app.insert_resource(MIN_SIZE);
        let roomy = redrawn(&mut app);
        assert!(!roomy.contains(notice), "{roomy}");
        let mut notices = app.world_mut().query_filtered::<&Node, With<Notice>>();
        let node = notices.single(app.world()).unwrap();
        assert_eq!(node.display, bevy_ui::Display::None);
    }

    #[test]
    fn the_frame_needs_the_minimum_size() {
        assert!(!fits(TerminalSize::new(127, 32)));
        assert!(!fits(TerminalSize::new(128, 31)));
        assert!(fits(MIN_SIZE));
    }
}
