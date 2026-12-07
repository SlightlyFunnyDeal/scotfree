//! Where each surface finds a scenario's base: beside the referring file on the
//! command line, inside the served directory for agents.

use super::common;

use serde_json::json;

use common::mcp::McpClient;
use common::{OPT_PLAN, scotfree, scratch_dir};

const EARLY: &str = "schema = 1\nbase = \"base.toml\"\n\n[plan]\nname = \"early\"\n";

/// Two scenarios, each the other's base.
const CYCLE: &[(&str, &str)] = &[
    ("a.toml", "schema = 1\nbase = \"b.toml\"\n"),
    ("b.toml", "schema = 1\nbase = \"a.toml\"\n"),
];

#[test]
fn scenarios_resolve_in_validate_and_project() {
    let dir = scratch_dir("cli-scenario", "base.toml", &[("early.toml", EARLY)]);
    let early = dir.join("early.toml");
    let ok = scotfree(&["validate", early.to_str().unwrap()]);
    assert!(ok.status.success(), "{ok:?}");
    let output = scotfree(&["project", early.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn scenario_base_cycles_are_detected() {
    let dir = scratch_dir("cli-cycle", "base.toml", CYCLE);
    let output = scotfree(&["validate", dir.join("a.toml").to_str().unwrap()]);
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("cycle"), "{stderr}");
}

#[test]
fn a_scenario_over_a_scenario_in_another_folder_resolves() {
    let later = "schema = 1\nbase = \"../early.toml\"\n\n[plan]\nname = \"later\"\n";
    let dir = scratch_dir(
        "cli-chain",
        "base.toml",
        &[("early.toml", EARLY), ("nested/later.toml", later)],
    );
    let later = dir.join("nested/later.toml");
    let ok = scotfree(&["validate", later.to_str().unwrap()]);
    assert!(ok.status.success(), "{ok:?}");
    let output = scotfree(&["project", later.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn an_overlay_written_into_another_folder_names_its_base_from_there() {
    let dir = scratch_dir("cli-overlay-nested", "base.toml", &[("opt.toml", OPT_PLAN)]);
    let overlay = dir.join("nested/best.toml");
    let overlay = overlay.to_str().unwrap();
    let plan = dir.join("opt.toml");
    let written = scotfree(&[
        "optimize",
        "order",
        plan.to_str().unwrap(),
        "--write",
        overlay,
    ]);
    assert!(written.status.success(), "{written:?}");
    let text = std::fs::read_to_string(overlay).unwrap();
    assert!(text.contains("base = \"../opt.toml\"\n"), "{text}");
    let projected = scotfree(&["project", overlay]);
    assert!(projected.status.success(), "{projected:?}");
}

#[test]
fn a_scenario_base_outside_the_root_is_never_read() {
    // The served root is `nested`; a valid plan sits just outside it.
    let dir = scratch_dir("mcp-base-escape", "outside.toml", &[]);
    let root = dir.join("nested");
    let outside = dir.join("outside.toml").canonicalize().unwrap();
    let escaping = EARLY.replace("base.toml", "../outside.toml");
    let absolute = EARLY.replace("base.toml", outside.to_str().unwrap());
    std::fs::write(root.join("up.toml"), &escaping).unwrap();
    std::fs::write(root.join("absolute.toml"), &absolute).unwrap();
    let mut client = McpClient::spawn(&root);
    for tool in ["validate_plan", "project_plan"] {
        let up = client.call_expecting_error(tool, json!({"path": "up.toml"}));
        assert!(up.contains("escapes"), "{tool}: {up}");
        let named = client.call_expecting_error(tool, json!({"path": "absolute.toml"}));
        assert!(named.contains("absolute"), "{tool}: {named}");
    }
    for toml in [escaping, absolute] {
        let refusal =
            client.call_expecting_error("write_plan", json!({"path": "new.toml", "toml": toml}));
        assert!(
            refusal.contains("escapes") || refusal.contains("absolute"),
            "{refusal}"
        );
    }
    assert!(!root.join("new.toml").exists());
}

#[test]
fn scenario_base_cycles_are_refused() {
    let root = scratch_dir("mcp-cycle", "plan.toml", CYCLE);
    let mut client = McpClient::spawn(&root);
    let refusal = client.call_expecting_error("validate_plan", json!({"path": "a.toml"}));
    assert!(refusal.contains("cycle"), "{refusal}");
}
