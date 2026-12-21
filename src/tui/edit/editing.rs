//! The item being edited: the snapshot its form's fields work on, what it
//! was when it was opened, and what is asked before an edit is dropped.

use std::ops::{Deref, DerefMut};

use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Mut};
use bevy_ecs::prelude::{
    ChildOf, Commands, Component, Entity, In, Query, Res, ResMut, Resource, With, World,
};
use bevy_ecs::system::SystemParam;
use bevy_input_focus::{FocusCause, InputFocus};
use plurimus::ui::modal::ModalOpen;

use super::build::{self, FormButton};
use super::domain::{Ops, Target};
use super::draft::{Draft, DraftEditor};
use super::table::{DomainTable, Row};
use crate::client::forms::edit::{Entry, ItemEdit};
use crate::tui::confirm::{Answer, Confirm};
use crate::tui::hints::Hints;
use crate::tui::journal;
use crate::tui::nav::FocusStop;
use crate::tui::overlay::{self, Standing};
use crate::tui::pane::Framed;
use toml::Table;

/// What is opened: the item at a row, or a new one.
#[derive(Clone, Copy)]
pub enum Slot {
    At(Row),
    New,
}

#[derive(Resource, Default)]
pub struct EditSession(pub(super) Option<Editing>);

/// The item open in the client's edit session, and where the TUI shows it.
pub(super) struct Editing {
    pub(super) entry: Entry,
    pub(super) ops: Ops,
    /// The table the item is one of; `None` for a single-item domain.
    pub(super) table: Option<Entity>,
    pub(super) form: Option<Entity>,
    /// Whether the form's widgets show the snapshot yet.
    pub(super) is_seeded: bool,
    /// Whether the keyboard is owed to the form's first field.
    pub(super) takes_keyboard: bool,
    /// The node of a page the form is drawn in, for a form asked a step at
    /// a time; `None` stands it over the page. A stepped form keeps what
    /// is typed whichever way it is left.
    pub(super) host: Option<Entity>,
    /// Whether the keyboard rests on the stepped form itself rather than
    /// in its fields, so the shell's plain keys reach until ⇥ goes in.
    pub(super) rests: bool,
}

impl Deref for Editing {
    type Target = ItemEdit;

    fn deref(&self) -> &ItemEdit {
        self.entry.edit()
    }
}

impl DerefMut for Editing {
    fn deref_mut(&mut self) -> &mut ItemEdit {
        self.entry.edit_mut()
    }
}

impl Editing {
    pub(super) fn new(ops: Ops, table: Option<Entity>, slot: Slot, draft: &Draft) -> Self {
        let index = match slot {
            Slot::At(Row(index)) => Some(index),
            Slot::New => None,
        };
        Self {
            entry: Entry::open(ops.form, draft, index),
            ops,
            table,
            form: None,
            is_seeded: false,
            takes_keyboard: false,
            host: None,
            rests: false,
        }
    }
}

/// The form standing over a table while one of its items is open.
#[derive(Component, Default, Debug)]
pub struct ItemForm;

pub(super) const ITEM_HINTS: Hints = Hints(&[("⇥", "next"), ("⏎", "apply"), ("esc", "close")]);
const STEPPED_HINTS: Hints = Hints(&[("⇥", "next"), ("⏎", "continue"), ("esc", "back")]);
const RESTING_HINTS: Hints = Hints(&[("⇥", "in"), ("⏎", "continue")]);

impl EditSession {
    pub fn is_dirty(&self) -> bool {
        self.0.as_ref().is_some_and(|editing| editing.is_dirty())
    }

    pub fn editing_table(&self) -> Option<Entity> {
        self.0.as_ref().and_then(|editing| editing.table)
    }

    pub fn is_open(&self) -> bool {
        self.0.is_some()
    }

    /// Whether the open item is a step's, drawn in its page.
    pub fn is_stepped(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|editing| editing.host.is_some())
    }

    /// What a stepped form's fields hold, typed but not yet applied.
    #[must_use]
    pub fn stepped_answers(&self) -> Option<&Table> {
        let editing = self.0.as_ref().filter(|editing| editing.host.is_some())?;
        Some(editing.snapshot())
    }

    /// Drops the item, edits and all: for a form whose page has gone.
    pub fn close(&mut self) {
        self.0 = None;
    }
}

/// Opens `row` of `ops` for editing - of `table` where the domain has
/// one - in the form that stands over the page, the keyboard in its first
/// field.
pub fn open_item(
    In((ops, table, slot)): In<(Ops, Option<Entity>, Slot)>,
    draft: Res<Draft>,
    mut state: SessionFocus,
) {
    if ops.target == Target::Draft
        && let Some(reason) = draft.refuse_if_read_only()
    {
        journal::warn(reason);
        return;
    }
    let mut editing = Editing::new(ops, table, slot, &draft);
    editing.takes_keyboard = true;
    state.session.0 = Some(editing);
}

/// Opens `ops`'s one item a step at a time: its form drawn in `host`, a
/// node of the page that asks it, the keyboard in its first field - or on
/// the form itself where it `rests`.
pub fn open_stepped(
    In((ops, host, rests)): In<(Ops, Entity, bool)>,
    draft: Res<Draft>,
    mut session: ResMut<EditSession>,
) {
    let mut editing = Editing::new(ops, None, Slot::At(Row(0)), &draft);
    editing.takes_keyboard = true;
    editing.host = Some(host);
    editing.rests = rests;
    session.0 = Some(editing);
}

/// Stands the open item in a form over the page, and takes the form down
/// when the session closes.
pub fn sync_item_form(
    mut session: ResMut<EditSession>,
    mut standing: Standing<ItemForm>,
    stepped: Query<Entity, With<SteppedForm>>,
    mut commands: Commands,
) {
    if !session.is_changed() {
        return;
    }
    let editing = session.bypass_change_detection().0.as_mut();
    // A stepped form goes with its session, or with the one it gives way to.
    if editing
        .as_ref()
        .is_none_or(|editing| editing.form.is_none())
    {
        for form in &stepped {
            commands.entity(form).try_despawn();
        }
    }
    let Some(editing) = editing else {
        if standing.is_open() {
            standing.close(&mut commands);
        }
        return;
    };
    if editing.form.is_some() {
        return;
    }
    if let Some(host) = editing.host {
        let form = commands
            .spawn((SteppedForm, build::stepped(), FocusStop, ChildOf(host)))
            .id();
        let hints = if editing.rests {
            RESTING_HINTS
        } else {
            STEPPED_HINTS
        };
        commands.entity(form).insert(hints);
        editing.form = Some(form);
        build::spawn_form(&mut commands, form, editing.ops, true);
        return;
    }
    let Some(form) = standing.open(&mut commands) else {
        return;
    };
    editing.form = Some(form);
    commands.entity(form).insert((
        build::centred(),
        Framed::over(editing.title()),
        ModalOpen,
        ITEM_HINTS,
    ));
    build::spawn_form(&mut commands, form, editing.ops, false);
}

/// A form drawn in a node of a page rather than over it.
#[derive(Component, Debug)]
pub struct SteppedForm;

/// Applies or discards the edits a question was asked about, as the
/// form's own buttons would.
fn resolve(
    In(applies): In<bool>,
    mut state: SessionFocus,
    mut editor: DraftEditor,
    mut commands: Commands,
) {
    let which = if applies {
        FormButton::Apply
    } else {
        FormButton::Discard
    };
    super::form::act(which, None, &mut state, &mut editor, &mut commands);
}

/// The session, and the table it leaves a cursor on.
#[derive(SystemParam)]
pub struct SessionFocus<'w, 's> {
    pub(super) session: ResMut<'w, EditSession>,
    focus: ResMut<'w, InputFocus>,
    overlays: ResMut<'w, overlay::Focus>,
    pub(super) tables: Query<'w, 's, &'static mut DomainTable>,
    pub confirm: ResMut<'w, Confirm>,
}

impl SessionFocus<'_, '_> {
    /// Whether the item holds edits leaving it would drop; where it does,
    /// what to do with them is asked.
    pub fn holds_back(&mut self) -> bool {
        let Some(editing) = self.session.0.as_ref().filter(|held| held.is_dirty()) else {
            return false;
        };
        let answer = |applies: bool| {
            move |commands: &mut Commands| {
                commands.run_system_cached_with(resolve, applies);
            }
        };
        // What is refused may already have moved the keyboard by the time
        // the question closes; cancelling gives it back to what held it.
        let resumed = self.focus.get();
        let resume = move |commands: &mut Commands| {
            commands.queue(move |world: &mut World| {
                world.resource_scope(|world, mut overlays: Mut<overlay::Focus>| {
                    overlays.rebase(resumed, &mut world.resource_mut::<InputFocus>());
                });
            });
        };
        self.confirm.ask_among(
            format!("{} has changes that were not applied.", editing.title()),
            vec![
                Answer::running("Cancel", resume),
                Answer::running("Discard", answer(false)).destructive(),
                Answer::running("Apply", answer(true)).primary(),
            ],
        );
        true
    }

    /// Gives `entity` the keyboard, or names it to be given it once what
    /// stands over the page - the question that closed the item - is gone.
    pub(super) fn focus(&mut self, entity: Entity) {
        self.overlays.rebase(Some(entity), &mut self.focus);
    }

    /// Gives `entity`, a widget of the form that stands, the keyboard now.
    pub(super) fn enter(&mut self, entity: Entity) {
        self.focus.set(entity, FocusCause::Navigated);
    }

    /// Stores the item into the draft and answers whether it took. A
    /// table's item then closes, leaving the cursor on it; a single item
    /// stays. A refusal keeps the values that caused it, reported under
    /// `label` or, with none, the kind of item.
    pub(super) fn apply(&mut self, label: Option<&str>, editor: &mut DraftEditor) -> bool {
        let Some(editing) = self.session.0.as_mut() else {
            return false;
        };
        // A tool's answers are held beside the plan, where no commit says
        // they moved.
        let is_beside = editing.ops.target == Target::Tool;
        let draft = editor.draft.bypass_change_detection();
        let applied = editing.apply(draft, label);
        if is_beside && applied.is_ok() {
            editor.draft.set_changed();
        }
        let index = match applied {
            Ok(Some(index)) => index,
            Ok(None) => {
                self.close();
                return true;
            }
            Err(refusal) => {
                journal::warn(refusal);
                return false;
            }
        };
        if let Some(mut table) = editing
            .table
            .and_then(|table| self.tables.get_mut(table).ok())
        {
            table.wanted = Some(Row(index));
            table.is_applied = true;
        }
        if editing.ops.target == Target::Draft {
            editor.commit();
        }
        self.close();
        true
    }

    /// Leaves the item: at once where it holds no edits, and once what is
    /// to become of them is known where it does.
    pub(super) fn leave(&mut self) {
        if !self.holds_back() {
            self.discard();
        }
    }

    pub(super) fn discard(&mut self) {
        if let Some(editing) = self.session.0.as_mut() {
            editing.entry.discard();
            editing.is_seeded = false;
        }
        self.close();
    }

    /// Closes the item: its form is taken down, and the keyboard goes back
    /// to what opened it.
    fn close(&mut self) {
        self.session.0 = None;
    }
}
