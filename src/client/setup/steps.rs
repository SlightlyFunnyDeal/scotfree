//! The new-plan questions in the steps a page asks them in: one question
//! a step, each under its section and with the words that lead into it,
//! between the welcome before them and the check after.

use serde::Serialize;
use toml::Table;

use super::FIELDS;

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
    /// The keys of the fields it asks, in the form's order.
    pub keys: &'static [&'static str],
    /// Whose Social Security statement the step can upload, where it can:
    /// `true` the partner's, `false` the first person's.
    pub statement: Option<bool>,
}

/// A page of the questions that asks nothing: the welcome, the check or
/// the finish.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Screen {
    /// The part of the questions it stands for.
    pub section: &'static str,
    /// Its heading.
    pub title: &'static str,
    /// What it says beneath the heading.
    pub lead: &'static str,
}

/// What a step stands at among the steps asked.
#[derive(Serialize, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StepPlace {
    /// Counted from one.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub place: usize,
    /// How many steps are asked.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub count: usize,
    /// The step asked before it; none for the first.
    pub before: Option<&'static str>,
    /// The step asked after it; none for the last.
    pub after: Option<&'static str>,
}

/// What the planner does, said before anything is asked.
pub const WELCOME: Screen = Screen {
    section: "Welcome",
    title: "Welcome to ScotFree",
    lead: "A retirement planner that runs on your own device. Describe your household once, and ScotFree works out every year from now to the end of the plan, taxes and all. A few short questions make a first plan; skip any you are unsure of, and change anything later.",
};

/// Every answer read back before the plan is made.
pub const CHECK: Screen = Screen {
    section: "Review",
    title: "Check your answers",
    lead: "Change anything before the plan is made; all of it can be changed later too.",
};

/// The plan just made, over its headline figures and where to go next.
pub const FINISH: Screen = Screen {
    section: "Done",
    title: "Your plan is made",
    lead: "Here is how it looks so far, in today's dollars. Every answer can be changed on the Plan tab.",
};

pub use crate::client::forms::offers::FEW_OFFERS;

/// The first person's statement step's lead where a file reaches the
/// planner only through its own folder, as on Android.
pub const STATEMENT_BY_FOLDER: &str = "Your earnings record is on it, so the plan works out your benefit rather than estimating it. Download it from ssa.gov/myaccount on a computer (\"Your Social Security Statement\", then \"Download your Statement Data as an XML file\"), connect this device by USB, and copy the file into the planner's plans folder.";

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

/// The welcome's ways to a plan, each a button's words and its line: the
/// questions, an example, and a plan file already made, in that order.
pub const WAYS: [(&str, &str); 3] = [
    (
        "Answer a few questions",
        "Make a first plan from your own household.",
    ),
    (
        "Start from an example",
        "Pick an example household, then change it to fit.",
    ),
    ("Open a plan file", "Open a plan you already have."),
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
        statement: None,
    }
}

/// A step that can upload a statement, the partner's where `is_partner`.
const fn statement_step(is_partner: bool, step: Step) -> Step {
    Step {
        statement: Some(is_partner),
        ..step
    }
}

/// Every question, in order: a step for each, holding every field but the
/// example's.
pub const STEPS: &[Step] = &[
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
        "What is your retirement age?",
        "The age you stop working, or stopped. A salary ends the year before. Tools can find the earliest age that still works.",
        &["retirement_age"],
    ),
    step(
        "partner-retirement",
        INCOME,
        "What is your partner's retirement age?",
        "The age they stop working, or stopped. A salary ends the year before.",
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
        "Before tax, in today's dollars; or what they last earned, if they have retired.",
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
    statement_step(
        false,
        step(
            "benefit",
            SOCIAL_SECURITY,
            "Do you have your Social Security statement?",
            "Your earnings record is on it, so the plan works out your benefit rather than estimating it. To get it, sign in to my Social Security at ssa.gov/myaccount, click \"Your Social Security Statement\", then click \"Download your Statement Data as an XML file\".",
            &["benefit_from", "social_security", "working_since"],
        ),
    ),
    statement_step(
        true,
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
];

/// The steps with a field on show for `answers`, in order.
#[must_use]
pub fn asked(answers: &Table) -> Vec<&'static Step> {
    let shown = |key: &&str| {
        FIELDS
            .iter()
            .any(|spec| spec.key == *key && spec.is_shown_for(answers))
    };
    STEPS
        .iter()
        .filter(|step| step.keys.iter().any(shown))
        .collect()
}

/// The first step of `asked` that is not among those `seen`: what a changed
/// answer newly asks, such as a partner's name once the filing is joint.
#[must_use]
pub fn follow_up<S: AsRef<str>>(seen: &[S], asked: &[&'static Step]) -> Option<&'static Step> {
    let is_seen = |step: &&&Step| seen.iter().any(|slug| slug.as_ref() == step.slug);
    asked.iter().find(|step| !is_seen(step)).copied()
}

/// The sections `asked` falls in, each once, in the order they come.
#[must_use]
pub fn sections(asked: &[&Step]) -> Vec<&'static str> {
    let mut sections: Vec<&'static str> = asked.iter().map(|step| step.section).collect();
    sections.dedup();
    sections
}

/// Where the step `slug` stands among `asked`; none where it is not asked.
#[must_use]
pub fn around(asked: &[&Step], slug: &str) -> Option<StepPlace> {
    let at = asked.iter().position(|step| step.slug == slug)?;
    Some(StepPlace {
        place: at + 1,
        count: asked.len(),
        before: at.checked_sub(1).map(|before| asked[before].slug),
        after: asked.get(at + 1).map(|after| after.slug),
    })
}
