//! The modal a file picker stands in: opened on the workspace, closed by a
//! choice or a dismissal, the path chosen handed to the picker's system.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::client::store::Store;
use bevy_app::{App, Update};
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::{Commands, Component, In, IntoScheduleConfigs, On, Res, ResMut, Resource};
use bevy_ecs::system::{SystemId, SystemParam};
use plurimus::ratatui_core::style::Style;
use plurimus::ratatui_core::text::Line;
use plurimus::ui::ValueChange;
use plurimus::ui::modal::{ModalDismiss, ModalOpen};
use plurimus::widget::UiWidget;
use plurimus::widgets::file_picker::{self, DirectorySource, FilePicker, SourceEntry};

use super::pickers;
use crate::tui::compare::Compared;
use crate::tui::hints::Hints;
use crate::tui::layout::{list_cursor, placed};
use crate::tui::overlay::{self, Standing};
use crate::tui::pane::Framed;
use crate::tui::picker::PROMPT;
use crate::tui::session::Session;
use crate::tui::theme::Theme;

const WIDTH: u16 = 64;
/// The path row, and the rows of the list under it.
const ROWS: u16 = 11;

const HINTS: Hints = Hints(&[
    ("↑↓", "move"),
    ("⏎", "pick"),
    ("⇥", "complete"),
    ("alt-↑", "parent"),
    ("esc", "close"),
]);

pub fn plugin(app: &mut App) {
    app.init_resource::<Browsing>();
    app.add_systems(Update, sync_browse.in_set(overlay::Settles));
    app.add_plugins(super::parts::plugin);
}

/// One file picker: what it is called, what it lists, and the system told
/// the path chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FilePick {
    pub(super) title: &'static str,
    /// The extensions of the files listed; directories always are.
    pub(super) extensions: &'static [&'static str],
    /// Whether a name no file has is offered as a file to write.
    pub(super) accepts_new: bool,
    pub(super) badges: Badges,
    pub(super) chosen: SystemId<In<PathBuf>>,
}

/// What a picker's rows say beside each file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Badges {
    None,
    /// `plan`, `scenario` or `invalid`, the last dimmed.
    Kind,
    /// The kind, or `compared` where the Compare page holds the file.
    Compared,
}

/// What the picker is dressed with as it is spawned.
#[derive(SystemParam)]
struct Dressing<'w> {
    theme: Res<'w, Theme>,
    compared: Res<'w, Compared>,
}

/// The file picker on show.
#[derive(Resource, Default, Debug)]
pub struct Browsing {
    pick: Option<FilePick>,
    /// The name the path field is opened holding.
    named: Option<&'static str>,
}

impl Browsing {
    pub fn open(&mut self, pick: FilePick) {
        self.open_named(pick, None);
    }

    /// Opens `pick` with `named` already typed, where there is one.
    pub fn open_named(&mut self, pick: FilePick, named: Option<&'static str>) {
        self.pick = Some(pick);
        self.named = named;
    }

    pub fn close(&mut self) {
        self.pick = None;
    }

    pub const fn is_open(&self) -> bool {
        self.pick.is_some()
    }
}

#[derive(Component, Default, Debug)]
struct BrowseRoot;

fn sync_browse(
    browsing: Res<Browsing>,
    session: Res<Session>,
    dressing: Dressing,
    mut standing: Standing<BrowseRoot>,
    mut commands: Commands,
) {
    if !browsing.is_changed() {
        return;
    }
    let Some(pick) = browsing.pick else {
        standing.close(&mut commands);
        return;
    };
    let Some(root) = standing.open(&mut commands) else {
        return;
    };
    commands
        .entity(root)
        .insert((
            overlay::centred(WIDTH, ROWS),
            Framed::over(pick.title),
            ModalOpen,
            HINTS,
        ))
        .observe(handle_dismiss);
    let dim = dressing.theme.dimmed();
    let mut field = FilePicker::new(session.workspace());
    if let Some(named) = browsing.named {
        field = field.with_path(named);
    }
    let mut picker = commands.spawn((
        field,
        super::parts::picker_keys(),
        UiWidget::default(),
        look(&pick, dim),
        file_picker::MatchStyle(dressing.theme.accented()),
        list_cursor(),
        super::parts::picker_grid(),
        placed(),
        ChildOf(root),
        file_picker::Source(Arc::new(StoreSource(Arc::clone(&session.store)))),
    ));
    let store = Arc::clone(&session.store);
    if let Some(decorator) = pickers::decorate(pick.badges, dim, &dressing.compared, store) {
        picker.insert(decorator);
    }
    let picker = picker.observe(handle_chosen).observe(handle_dismiss).id();
    standing.focus(picker);
}

fn look(pick: &FilePick, dim: Style) -> file_picker::Look {
    file_picker::Look::default()
        .with_extensions(pick.extensions.iter().copied())
        .with_accepts_new(pick.accepts_new)
        .with_prompt(Line::styled(PROMPT, dim))
}

fn handle_chosen(
    chosen: On<ValueChange<PathBuf>>,
    mut browsing: ResMut<Browsing>,
    mut commands: Commands,
) {
    if let Some(pick) = browsing.pick.take() {
        commands.run_system_with(pick.chosen, chosen.value.clone());
    }
}

/// Esc on the picker and a click outside the frame both land here.
fn handle_dismiss(dismissed: On<ModalDismiss>, mut browsing: ResMut<Browsing>) {
    if !overlay::closes(&dismissed) {
        return;
    }
    browsing.close();
}

/// The session's store as the file picker lists it.
#[derive(Debug)]
struct StoreSource(Arc<dyn Store>);

impl DirectorySource for StoreSource {
    fn list(&self, directory: &Path) -> io::Result<Vec<SourceEntry>> {
        let entries = self.0.list(directory)?.into_iter().map(|entry| {
            if entry.is_dir {
                SourceEntry::directory(entry.name)
            } else {
                SourceEntry::file(entry.name)
            }
        });
        Ok(entries.collect())
    }
}
