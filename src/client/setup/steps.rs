//! The new-plan questions in the steps a page asks them in: one question
//! a step, each under its section and with the words that lead into it.

use serde::Serialize;

/// One step of the new-plan questions.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Step {
    /// How the step is addressed.
    pub slug: &'static str,
    /// The part of the questions it belongs to.
    pub section: &'static str,
    /// The question, as it is asked.
    pub title: &'static str,
    /// What leads into the question: why it is asked, or how to answer it.
    pub lead: &'static str,
    /// The keys of the fields it asks, in the form's order; none for the
    /// welcome and the check.
    pub keys: &'static [&'static str],
}

/// The step that says what the planner does before anything is asked.
pub const WELCOME: &str = "welcome";
/// The step that reads every answer back before the plan is made.
pub const CHECK: &str = "check";

/// What the welcome says the planner does, each a heading and its line.
pub const FEATURES: &[(&str, &str)] = &[
    (
        "Every year, taxed",
        "Federal and state income tax and Social Security, worked out year by year to the plan's end.",
    ),
    (
        "Many markets",
        "Your plan run through many random markets and every stretch of market history, to show how surely the money lasts.",
    ),
    (
        "Better choices",
        "Searches for a Roth conversion ladder, Social Security claim ages, a withdrawal order, the most you could spend and the earliest you could retire.",
    ),
    (
        "Yours alone",
        "No account and no server: your plans stay on your own device.",
    ),
];

const BASICS: &str = "Basics";
const ACCOUNTS: &str = "Accounts";
const INCOME: &str = "Income";
const SOCIAL_SECURITY: &str = "Social Security";
const SPENDING: &str = "Spending";

const fn step(
    slug: &'static str,
    section: &'static str,
    title: &'static str,
    lead: &'static str,
    keys: &'static [&'static str],
) -> Step {
    Step {
        slug,
        section,
        title,
        lead,
        keys,
    }
}

/// Every step, in order: the welcome, a step for each question holding
/// every field but the example's, and the check.
pub const STEPS: &[Step] = &[
    step(
        WELCOME,
        "Welcome",
        "Welcome to ScotFree",
        "A retirement planner that runs on your own device. Describe your household once, and ScotFree works out every year from now to the end of the plan, taxes and all. A few short questions make a first plan; skip any you are unsure of, and change anything later.",
        &[],
    ),
    step(
        "household",
        BASICS,
        "Who is this plan for?",
        "Your filing status sets the tax brackets. A married couple filing jointly plans together.",
        &["filing"],
    ),
    step(
        "stage",
        BASICS,
        "Are you still working?",
        "Choose retired if no salary comes in any more.",
        &["stage"],
    ),
    step(
        "name",
        BASICS,
        "What's your first name?",
        "It labels what is yours in the plan.",
        &["name"],
    ),
    step(
        "birth",
        BASICS,
        "When were you born?",
        "A year is enough. The full date times Social Security to the month.",
        &["birth"],
    ),
    step(
        "partner-name",
        BASICS,
        "What's your partner's first name?",
        "It labels what is theirs.",
        &["partner_name"],
    ),
    step(
        "partner-birth",
        BASICS,
        "When was your partner born?",
        "A year is enough, or the full date.",
        &["partner_birth"],
    ),
    step(
        "state",
        BASICS,
        "Where do you live?",
        "Your state decides the income tax each year pays. A move can be added later.",
        &["state"],
    ),
    step(
        "accounts",
        ACCOUNTS,
        "Which of these do you have?",
        "Pick every kind the household has. A balance for each comes next.",
        &[
            "has_workplace",
            "has_ira",
            "has_roth",
            "has_hsa",
            "has_brokerage",
            "has_cash",
        ],
    ),
    step(
        "workplace",
        ACCOUNTS,
        "How much is in your workplace plans?",
        "Add up every plan of this kind. Separate accounts can be listed later.",
        &["workplace", "partner_workplace"],
    ),
    step(
        "saving",
        ACCOUNTS,
        "What share of your salary goes into it?",
        "What you put in each year, before any employer match. Your pay stub or your plan's website shows it.",
        &["workplace_saving", "partner_workplace_saving"],
    ),
    step(
        "match",
        ACCOUNTS,
        "Does your employer match what you put in?",
        "Most plans state a match as a share of what you put in, up to a share of your salary: 50% up to 6% adds 3% of salary when you put in 6%.",
        &[
            "has_match",
            "employer_match",
            "employer_match_up_to",
            "partner_has_match",
            "partner_employer_match",
            "partner_employer_match_up_to",
        ],
    ),
    step(
        "ira",
        ACCOUNTS,
        "How much is in your traditional IRAs?",
        "Add up every account of this kind.",
        &["ira", "partner_ira"],
    ),
    step(
        "roth",
        ACCOUNTS,
        "How much is in your Roth accounts?",
        "Roth IRAs and Roth 401(k)s, added up.",
        &["roth", "partner_roth"],
    ),
    step(
        "hsa",
        ACCOUNTS,
        "How much is in your health savings account?",
        "Add up every HSA the household has.",
        &["hsa"],
    ),
    step(
        "brokerage",
        ACCOUNTS,
        "How much is in your brokerage accounts?",
        "Taxable investments, added up.",
        &["brokerage"],
    ),
    step(
        "cash",
        ACCOUNTS,
        "How much is in savings and checking?",
        "Cash, CDs and money market, added up.",
        &["cash"],
    ),
    step(
        "retirement",
        INCOME,
        "When do you stop working?",
        "Your salary ends the year before. Tools can find the earliest age that still works.",
        &["retirement_age"],
    ),
    step(
        "partner-retirement",
        INCOME,
        "When does your partner stop working?",
        "Their salary ends the year before.",
        &["partner_retirement_age"],
    ),
    step(
        "salary",
        INCOME,
        "What do you earn in a year?",
        "Before tax, in today's dollars; or what you last earned, if you have retired.",
        &["salary"],
    ),
    step(
        "partner-salary",
        INCOME,
        "What does your partner earn in a year?",
        "Before tax, in today's dollars.",
        &["partner_salary"],
    ),
    step(
        "pension",
        INCOME,
        "Do you expect a pension?",
        "A defined-benefit pension from an employer or the government. Other income can be added later.",
        &["has_pension", "pension_amount", "pension_age"],
    ),
    step(
        "partner-pension",
        INCOME,
        "Does your partner expect a pension?",
        "A defined-benefit pension of their own.",
        &[
            "partner_has_pension",
            "partner_pension_amount",
            "partner_pension_age",
        ],
    ),
    step(
        "benefit",
        SOCIAL_SECURITY,
        "Do you have your Social Security statement?",
        "Your earnings record is on it, so the plan works out your benefit rather than estimating it. To get it, sign in to my Social Security at ssa.gov/myaccount, click \"Your Social Security Statement\", then click \"Download your Statement Data as an XML file\".",
        &["benefit_from", "social_security", "working_since"],
    ),
    step(
        "partner-benefit",
        SOCIAL_SECURITY,
        "Does your partner have a Social Security statement?",
        "The same file, from their own my Social Security account at ssa.gov/myaccount.",
        &[
            "partner_benefit_from",
            "partner_social_security",
            "partner_working_since",
        ],
    ),
    step(
        "claim",
        SOCIAL_SECURITY,
        "When do you start Social Security?",
        "Any age from 62 to 70; waiting raises the benefit. Tools can search for the best age.",
        &["claim_age"],
    ),
    step(
        "partner-claim",
        SOCIAL_SECURITY,
        "When does your partner start Social Security?",
        "Any age from 62 to 70.",
        &["partner_claim_age"],
    ),
    step(
        "spending",
        SPENDING,
        "What do you spend in a year?",
        "Everything but tax and saving, in today's dollars; a rough figure is fine. Once the plan is made, Tools can estimate it from your bank's exports.",
        &[
            "spending_by_category",
            "spending",
            "spending_home",
            "spending_food",
            "spending_health",
            "spending_transport",
            "spending_other",
        ],
    ),
    step(
        CHECK,
        "Review",
        "Check your answers",
        "Change anything before the plan is made; all of it can be changed later too.",
        &[],
    ),
];

#[cfg(test)]
mod tests {
    use toml::Table;

    use crate::engine::tax::FIRST_WORKING_AGE;

    use super::STEPS;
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
    fn the_welcome_opens_each_section_runs_unbroken_and_the_check_closes() {
        assert_eq!(STEPS.first().map(|step| step.slug), Some(super::WELCOME));
        assert_eq!(STEPS.last().map(|step| step.slug), Some(super::CHECK));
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
        assert!(STEPS.iter().all(|step| !step.lead.is_empty()));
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
}
