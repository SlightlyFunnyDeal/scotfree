use toml::Table;

use crate::engine::tax::FIRST_WORKING_AGE;

use super::steps::{CHECK, STEPS, Step, WELCOME, around, asked, follow_up, sections};
use crate::client::setup::FIELDS;
use crate::client::setup::generate::{DEFAULT_CLAIM_AGE, DEFAULT_RETIREMENT_AGE};

#[test]
fn the_steps_hold_every_answer_once_in_the_form_s_order() {
    let stepped: Vec<&str> = STEPS.iter().flat_map(|step| step.keys).copied().collect();
    let answered: Vec<&str> = FIELDS[1..].iter().map(|spec| spec.key).collect();
    assert_eq!(FIELDS[0].key, "example");
    assert_eq!(stepped, answered);
}

#[test]
fn each_section_runs_unbroken_and_neither_screen_s_is_a_question_s() {
    let mut sections: Vec<&str> = STEPS.iter().map(|step| step.section).collect();
    sections.dedup();
    let mut once = sections.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(
        sections.len(),
        once.len(),
        "a section comes back: {sections:?}"
    );
    assert!(!sections.contains(&WELCOME.section));
    assert!(!sections.contains(&CHECK.section));
    assert!(STEPS.iter().all(|step| !step.lead.is_empty()));
}

fn answers(text: &str) -> Table {
    toml::from_str(text).expect("parses")
}

#[test]
fn a_step_is_asked_only_with_a_field_on_show() {
    let single = asked(&answers("filing = \"single\""));
    let joint = asked(&answers("filing = \"married-joint\""));
    let slugs = |steps: &[&Step]| steps.iter().map(|step| step.slug).collect::<Vec<_>>();
    assert!(
        !slugs(&single)
            .iter()
            .any(|slug| slug.starts_with("partner"))
    );
    assert!(slugs(&joint).contains(&"partner-benefit"));
    assert_eq!(sections(&single), sections(&joint));
    assert_eq!(
        sections(&single),
        [
            "Basics",
            "Accounts",
            "Income",
            "Social Security",
            "Spending"
        ]
    );
}

#[test]
fn a_changed_answer_s_new_steps_follow_in_order() {
    let mut seen: Vec<&str> = (asked(&answers("filing = \"single\"")).iter())
        .map(|step| step.slug)
        .collect();
    let joint = asked(&answers("filing = \"married-joint\""));
    let mut followed = Vec::new();
    while let Some(step) = follow_up(&seen, &joint) {
        seen.push(step.slug);
        followed.push(step.slug);
    }
    assert_eq!(followed[..2], ["partner-name", "partner-birth"]);
    assert_eq!(seen.len(), joint.len());
}

#[test]
fn the_first_step_has_nothing_before_and_the_last_nothing_after() {
    let single = asked(&answers("filing = \"single\""));
    let first = around(&single, "household").expect("asked");
    assert_eq!((first.place, first.count), (1, single.len()));
    assert_eq!(first.before, None);
    assert_eq!(first.after, Some(single[1].slug));
    let last = around(&single, "spending").expect("asked");
    assert_eq!((last.place, last.after), (single.len(), None));
    assert_eq!(around(&single, "partner-name"), None);
}

#[test]
fn the_benefit_steps_upload_their_own_person_s_statement() {
    let marked: Vec<(&str, bool)> = STEPS
        .iter()
        .filter_map(|step| Some((step.slug, step.statement?)))
        .collect();
    assert_eq!(marked, [("benefit", false), ("partner-benefit", true)]);
}

fn shown(filing: &str) -> Vec<&'static str> {
    let answers: Table = toml::from_str(&format!("filing = \"{filing}\"")).expect("parses");
    let partner = STEPS.iter().filter(|step| step.slug.starts_with("partner"));
    let partner: Vec<&str> = partner.flat_map(|step| step.keys).copied().collect();
    FIELDS
        .iter()
        .filter(|spec| partner.contains(&spec.key) && spec.is_shown_for(&answers))
        .map(|spec| spec.key)
        .collect()
}

#[test]
fn only_a_joint_filer_is_asked_about_a_partner() {
    assert_eq!(shown("single"), [] as [&str; 0]);
    assert_eq!(
        shown("married-joint"),
        [
            "partner_name",
            "partner_birth",
            "partner_retirement_age",
            "partner_salary",
            "partner_has_pension",
            "partner_benefit_from",
            "partner_working_since",
            "partner_claim_age"
        ]
    );
}

#[test]
fn a_blank_reads_as_what_the_plan_is_made_with() {
    let blank = |key: &str| {
        let spec = FIELDS.iter().find(|spec| spec.key == key);
        spec.expect("a field").blank_word()
    };
    assert_eq!(blank("retirement_age"), DEFAULT_RETIREMENT_AGE.to_string());
    assert_eq!(blank("claim_age"), DEFAULT_CLAIM_AGE.to_string());
    assert_eq!(blank("partner_claim_age"), DEFAULT_CLAIM_AGE.to_string());
    assert!(blank("working_since").ends_with(&FIRST_WORKING_AGE.to_string()));
    assert!(blank("partner_working_since").ends_with(&FIRST_WORKING_AGE.to_string()));
}

#[test]
fn a_default_is_said_as_one_and_a_required_answer_has_no_placeholder() {
    let field = |key: &str| FIELDS.iter().find(|spec| spec.key == key).expect("a field");
    let age = DEFAULT_RETIREMENT_AGE.to_string();
    let retirement = field("retirement_age");
    assert_eq!(retirement.placeholder(), Some(format!("Blank is {age}")));
    assert_eq!(retirement.unstated(), format!("{age}, the default"));
    let working = field("working_since");
    assert_eq!(
        working.placeholder().as_deref(),
        Some(working.unstated().as_str())
    );
    assert_eq!(field("salary").placeholder(), None);
    assert_eq!(field("name").placeholder(), None);
}
