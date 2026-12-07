//! The cycle an overlay runs: take down what stands, take the keyboard
//! where nothing did, give it back when it closes.

use bevy_ecs::entity::Entities;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, Entity, Query, ResMut, With};
use bevy_ecs::system::SystemParam;
use bevy_input_focus::tab_navigation::TabGroup;
use bevy_input_focus::{FocusCause, InputFocus};
use plurimus::ui::ComputedWidgetArea;

use super::Focus;
use super::band::Band;
use crate::tui::layout::Body;
use crate::tui::motion::{Arriving, Cues, Leaves, Play};
use crate::tui::scope::KeyScope;

/// One kind of overlay, spawned as it opens and despawned as it closes.
/// `Marker` is the component its root is marked with. Taking the keyboard
/// and giving it back are the two ends of one stack, and an overlay that
/// reaches them through [`Standing::open`] and [`Standing::close`] has no
/// path that takes without drawing.
#[derive(SystemParam)]
pub struct Standing<'w, 's, Marker: Component + Default> {
    open: Query<
        'w,
        's,
        (
            Entity,
            Option<&'static ComputedWidgetArea>,
            Option<&'static Leaves>,
        ),
        With<Marker>,
    >,
    body: Query<'w, 's, Entity, With<Body>>,
    cues: ResMut<'w, Cues>,
    focus: ResMut<'w, InputFocus>,
    taken: ResMut<'w, Focus>,
    entities: &'w Entities,
}

impl<Marker: Component + Default> Standing<'_, '_, Marker> {
    /// Takes down what stands and answers with the overlay's new root,
    /// marked, hung under the body, keeping the arrows and ⇥ among what it
    /// holds, and lifted to its band's layer.
    /// `None` is a shell with no body to hang one under.
    pub fn open(&mut self, commands: &mut Commands) -> Option<Entity> {
        self.take_down(commands);
        let Ok(body) = self.body.single() else {
            self.take_back();
            return None;
        };
        let band = Band::at(self.taken.take::<Marker>(&self.focus));
        let root = commands
            .spawn((
                Marker::default(),
                Arriving,
                KeyScope::All,
                TabGroup::modal(),
                ChildOf(body),
                band,
                band.layer(),
            ))
            .id();
        Some(root)
    }

    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Takes down what stands, which leaves as its kind does, and gives the
    /// keyboard back.
    pub fn close(&mut self, commands: &mut Commands) {
        for (_, area, leaves) in &self.open {
            if let Some(area) = area {
                let leaves = leaves.copied().unwrap_or_default();
                self.cues.play(Play::Exit(leaves), area.0);
            }
        }
        self.take_down(commands);
        self.take_back();
    }

    /// Gives the keyboard to what the overlay drew.
    pub fn focus(&mut self, inner: Entity) {
        self.focus.set(inner, FocusCause::Navigated);
    }

    fn take_down(&mut self, commands: &mut Commands) {
        for (open, ..) in &self.open {
            commands.entity(open).despawn();
        }
    }

    fn take_back(&mut self) {
        self.taken.restore::<Marker>(&mut self.focus, self.entities);
    }
}

#[cfg(test)]
mod tests {
    use bevy_app::App;
    use bevy_ecs::system::RunSystemOnce;
    use plurimus::ratatui_widgets::clear::Clear;
    use plurimus::widget::{UiStackIndex, UiWidget};

    use super::*;
    use crate::tui::support::{SIZE, headless_app};

    #[derive(Component, Default)]
    struct Under;

    #[derive(Component, Default)]
    struct Above;

    /// Opens the `Marker` overlay and answers with a widget drawn in it.
    fn open<Marker: Component + Default>(app: &mut App) -> Entity {
        let world = app.world_mut();
        let root = world
            .run_system_once(|mut standing: Standing<Marker>, mut commands: Commands| {
                standing.open(&mut commands)
            })
            .unwrap()
            .expect("the shell has a body");
        world.spawn((UiWidget::new(Clear), ChildOf(root))).id()
    }

    #[test]
    fn an_overlay_opened_again_stays_under_the_one_over_it() {
        let mut app = headless_app(SIZE);
        open::<Under>(&mut app);
        let above = open::<Above>(&mut app);
        let under = open::<Under>(&mut app);
        app.update();
        let position = |widget| app.world().get::<UiStackIndex>(widget).copied().unwrap();
        assert!(
            position(above) > position(under),
            "the later child is drawn beneath: {:?} over {:?}",
            position(above),
            position(under)
        );
    }
}
