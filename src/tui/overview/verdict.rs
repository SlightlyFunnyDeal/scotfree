//! The verdict strip: whether the money lasts, how often it would across
//! random markets in the colour of its zone, the least the household holds
//! once it stops earning, and what it ends with, each in a pane titled
//! for what it says. ⏎ on the Success tile opens the Monte Carlo page.

use crate::client::overview::{STRIP, View};
use crate::client::searches::markets::{self, Markets};
use crate::engine::market::MonteCarlo;
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, Query, Ref, Res};
use bevy_ui::{FlexDirection, Node};
use plurimus::ratatui_core::style::{Modifier, Style};
use plurimus::ratatui_core::text::Line;

use crate::tui::hints::Hints;
use crate::tui::layout::{fixed, growing};
use crate::tui::nav::{FocusStop, Page};
use crate::tui::pane::{BORDERS, Pane};
use crate::tui::session::Projected;
use crate::tui::success::{Success, Successes};
use crate::tui::theme::{Hung, Theme, hang, say};
use crate::tui::tools::markets::zone_style;
use crate::tui::tools::{EnterRuns, handle_enter};

use super::Viewed;

/// A tile's value between its pane's borders.
const STRIP_ROWS: f32 = BORDERS as f32 + 1.0;
const TILE_COUNT: usize = STRIP.len();
/// The Success tile's place in the strip.
pub(crate) const SUCCESS_AT: usize = 1;

/// A tile's value, by its place in the strip.
#[derive(Component, Clone, Copy)]
pub(crate) struct TileAt(pub(crate) usize);

/// The strip, at the top of `view`.
pub(crate) fn spawn(commands: &mut Commands, view: Entity) {
    let strip = Node {
        flex_direction: FlexDirection::Row,
        ..fixed(STRIP_ROWS)
    };
    let strip = commands.spawn((strip, ChildOf(view))).id();
    for (place, label) in STRIP.into_iter().enumerate() {
        let framed = Pane::new(label).sharing(1.0).spawn(commands, strip);
        let tile = commands
            .spawn((TileAt(place), growing(), ChildOf(framed)))
            .id();
        hang(commands, tile);
        if place == SUCCESS_AT {
            let page = Page::MonteCarlo.label();
            commands
                .entity(tile)
                .insert((FocusStop, EnterRuns(page), Hints(&[("⏎", "markets")])))
                .observe(handle_enter);
        }
    }
}

struct Tile {
    value: String,
    /// What the value is drawn in, past bold.
    style: Style,
}

impl Tile {
    fn line(&self) -> Line<'static> {
        Line::styled(
            format!(" {}", self.value),
            self.style.add_modifier(Modifier::BOLD),
        )
    }
}

/// The share of markets survived, and of how many.
pub(crate) fn success_text(success: Success, projected: &Projected) -> String {
    match success {
        Success::Rate(rate) => {
            let trials = usize::try_from(projected.plan.market().trials()).unwrap_or_default();
            markets::verdict_of(rate, trials, <MonteCarlo as Markets>::RUN_NOUN)
        }
        _ => success.text(),
    }
}

/// The strip's tiles in the client's order: the money's last year in the
/// tone of a warning where it runs short, and the success in its zone's.
fn tiles(view: &View, success: (Success, String), theme: &Theme) -> [Tile; TILE_COUNT] {
    let (success, said) = success;
    let lasts = if view.shortfall.is_some() {
        theme.exceeded()
    } else {
        Style::new()
    };
    let surely = match success {
        Success::Rate(rate) => zone_style(rate, theme),
        _ => Style::new(),
    };
    [
        (view.money_lasts.clone(), lasts),
        (said, surely),
        (view.low_point.clone(), Style::new()),
        (view.ends_with.clone(), Style::new()),
    ]
    .map(|(value, style)| Tile { value, style })
}

/// Says each tile again whenever what it reads moves: the page as the
/// client says it and the theme for every one, and the Success tile also
/// its answer. A strip spawned since says all of it.
pub(super) fn refresh(
    (viewed, projected, theme): (Res<Viewed>, Res<Projected>, Res<Theme>),
    successes: Res<Successes>,
    parts: Query<(&Hung, Ref<TileAt>)>,
    mut commands: Commands,
) {
    let is_moved = viewed.is_changed() || theme.is_changed();
    let is_success_moved = is_moved || successes.is_changed();
    let Some(view) = &viewed.0 else {
        return;
    };
    if !is_success_moved && !parts.iter().any(|(_, at)| at.is_added()) {
        return;
    }
    let success = successes.of(&projected.plan);
    let tiles = tiles(view, (success, success_text(success, &projected)), &theme);
    for (Hung(tile), at) in &parts {
        let TileAt(place) = *at;
        let is_stale = at.is_added()
            || if place == SUCCESS_AT {
                is_success_moved
            } else {
                is_moved
            };
        if is_stale {
            say(&mut commands, *tile, tiles[place].line(), &theme);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::support::{TEST_PLAN, projected_from, test_projected};

    fn tiles_of(projected: &Projected, nominal: bool, success: Success) -> [Tile; TILE_COUNT] {
        let view = View::new(projected, nominal);
        let said = success_text(success, projected);
        tiles(&view, (success, said), &Theme::default())
    }

    #[test]
    fn the_tiles_follow_the_basis_and_the_success_answered() {
        let projected = test_projected();
        let values = |nominal, success| tiles_of(&projected, nominal, success).map(|it| it.value);
        let todays = values(false, Success::Rate(0.997));
        let nominal = values(true, Success::Rate(0.997));
        assert_eq!(todays[1], "99.7% of 1,000 markets");
        assert_ne!(todays[2], nominal[2], "the low point follows the basis");
        assert_ne!(todays[3], nominal[3], "what it ends with follows the basis");
        assert!(todays[3].starts_with('$'), "{}", todays[3]);
        let running = Success::Running {
            done: 340,
            total: 1000,
        };
        assert_eq!(values(false, running)[1], "running 340 of 1,000");
    }

    #[test]
    fn the_money_lasts_tile_warns_only_of_a_plan_that_runs_short() {
        let theme = Theme::default();
        let lasting = &tiles_of(&test_projected(), false, Success::Waiting)[0];
        assert_eq!(
            (lasting.value.as_str(), lasting.style),
            ("Never short", Style::new())
        );
        let short = projected_from(&TEST_PLAN.replace("amount = 60000", "amount = 95000"));
        let year = short.projection.summary(true).first_unfunded_year.unwrap();
        let tile = &tiles_of(&short, false, Success::Waiting)[0];
        assert_eq!(tile.value, format!("Through {}", year - 1));
        assert_eq!(tile.style, theme.exceeded());
    }

    #[test]
    fn the_success_is_drawn_in_its_zone() {
        let theme = Theme::default();
        let projected = test_projected();
        let styled = |success| tiles_of(&projected, false, success)[SUCCESS_AT].style;
        assert_eq!(styled(Success::Rate(0.95)), Style::new().fg(theme.good));
        assert_eq!(styled(Success::Rate(0.2)), theme.exceeded());
        assert_eq!(styled(Success::Waiting), Style::new());
    }
}
