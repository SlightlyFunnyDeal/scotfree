//! The shell over a workspace kept in memory: listed, opened, saved, and
//! followed as it is on disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy_input::keyboard::Key;

use crate::tui::session::{Projected, Session};
use crate::tui::store::Store;
use crate::tui::store::memory::MemoryStore;
use crate::tui::support::{
    CTRL, Headless, SIZE, TEST_PLAN, character, commit_edit, headless_app_over, is_browsing,
    let_pass, picker_rows, press_key, press_key_with, scenario_over, type_text,
};
use crate::tui::watch::POLL_SECONDS;

const WORKSPACE: &str = "/workspace";

/// A workspace holding a plan and a scenario over it, in a backend another
/// tab could share.
fn workspace(backend: &MemoryStore) -> Arc<dyn Store> {
    let store = backend.clone();
    store.create_dir_all(Path::new(WORKSPACE)).unwrap();
    store.write(&file("plan.toml"), TEST_PLAN).unwrap();
    store
        .write(&file("variant.toml"), &scenario_over("plan.toml"))
        .unwrap();
    Arc::new(store)
}

fn file(name: &str) -> PathBuf {
    Path::new(WORKSPACE).join(name)
}

fn plan_name(app: &Headless) -> Option<String> {
    app.world().resource::<Projected>().plan.plan.name.clone()
}

#[test]
fn the_workspace_lists_with_its_badges_and_a_scenario_opens_through_it() {
    let backend = MemoryStore::default();
    let mut app = headless_app_over(workspace(&backend), PathBuf::from(WORKSPACE), SIZE);
    assert!(is_browsing(&app));
    app.update();
    let rows = picker_rows(&mut app);
    for row in [("plan.toml", "plan"), ("variant.toml", "scenario")] {
        let row = (row.0.to_owned(), row.1.to_owned());
        assert!(rows.contains(&row), "{rows:?}");
    }
    type_text(&mut app, "variant");
    press_key(&mut app, Key::Enter);
    app.update();
    let session = app.world().resource::<Session>();
    assert_eq!(
        session.plan_path.as_deref(),
        Some(file("variant.toml").as_path())
    );
    assert_eq!(plan_name(&app).as_deref(), Some("variant"));
}

#[test]
fn a_save_is_written_into_the_store() {
    let backend = MemoryStore::default();
    let store = workspace(&backend);
    let mut app = headless_app_over(Arc::clone(&store), file("plan.toml"), SIZE);
    commit_edit(&mut app, |plan| plan.plan.name = Some("renamed".to_owned()));
    press_key_with(&mut app, character('s'), CTRL);
    let saved = store.read(&file("plan.toml")).unwrap();
    assert!(saved.contains("name = \"renamed\""), "{saved}");
}

#[test]
fn a_write_from_another_tab_is_followed() {
    let backend = MemoryStore::default();
    let mut app = headless_app_over(workspace(&backend), file("plan.toml"), SIZE);
    let other_tab = backend;
    let renamed = TEST_PLAN.replace("name = \"test-plan\"", "name = \"elsewhere\"");
    other_tab.write(&file("plan.toml"), &renamed).unwrap();
    let_pass(&mut app, std::time::Duration::from_secs_f32(POLL_SECONDS));
    assert_eq!(plan_name(&app).as_deref(), Some("elsewhere"));
}
