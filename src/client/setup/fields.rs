//! The new-plan form's fields, in the order the wizard asks them, and when
//! each is on show.

use toml::{Table, Value};

use crate::client::forms::FieldSpec;
use crate::client::forms::offers::Vocabulary;
use crate::engine::plan::FilingStatus;

use super::{FIGURE, LifeStage};

/// Whether the household is described by the answers rather than taken
/// from an example, which is when there is anything to answer.
fn is_answered(answers: &Table) -> bool {
    !answers.contains_key("example")
}

/// Whether the answers describe a household filing jointly, which is when
/// there is a partner to ask about.
fn is_joint(answers: &Table) -> bool {
    is_answered(answers) && said(answers, "filing", FilingStatus::MarriedJoint.as_str())
}

fn said(answers: &Table, key: &str, word: &str) -> bool {
    answers.get(key).and_then(Value::as_str) == Some(word)
}

fn ticked(answers: &Table, key: &str) -> bool {
    is_answered(answers) && answers.get(key).and_then(Value::as_bool) == Some(true)
}

fn is_working(answers: &Table) -> bool {
    is_answered(answers) && !said(answers, "stage", LifeStage::Retired.as_str())
}

fn has_workplace(answers: &Table) -> bool {
    ticked(answers, "has_workplace")
}

fn joint_workplace(answers: &Table) -> bool {
    has_workplace(answers) && is_joint(answers)
}

fn saves_at_work(answers: &Table) -> bool {
    has_workplace(answers) && is_working(answers)
}

fn partner_saves_at_work(answers: &Table) -> bool {
    saves_at_work(answers) && is_joint(answers)
}

fn is_matched(answers: &Table) -> bool {
    saves_at_work(answers) && ticked(answers, "has_match")
}

fn partner_is_matched(answers: &Table) -> bool {
    partner_saves_at_work(answers) && ticked(answers, "partner_has_match")
}

fn has_ira(answers: &Table) -> bool {
    ticked(answers, "has_ira")
}

fn joint_ira(answers: &Table) -> bool {
    has_ira(answers) && is_joint(answers)
}

fn has_roth(answers: &Table) -> bool {
    ticked(answers, "has_roth")
}

fn joint_roth(answers: &Table) -> bool {
    has_roth(answers) && is_joint(answers)
}

fn has_hsa(answers: &Table) -> bool {
    ticked(answers, "has_hsa")
}

fn has_brokerage(answers: &Table) -> bool {
    ticked(answers, "has_brokerage")
}

fn has_cash(answers: &Table) -> bool {
    ticked(answers, "has_cash")
}

fn has_pension(answers: &Table) -> bool {
    ticked(answers, "has_pension")
}

fn partner_has_pension(answers: &Table) -> bool {
    is_joint(answers) && ticked(answers, "partner_has_pension")
}

fn is_figure(answers: &Table) -> bool {
    is_answered(answers) && said(answers, "benefit_from", FIGURE)
}

fn partner_is_figure(answers: &Table) -> bool {
    is_joint(answers) && said(answers, "partner_benefit_from", FIGURE)
}

/// Whether the benefit is estimated from salary, the one use of when the
/// person started working.
fn is_estimated(answers: &Table) -> bool {
    is_answered(answers) && !answers.contains_key("benefit_from")
}

fn partner_is_estimated(answers: &Table) -> bool {
    is_joint(answers) && !answers.contains_key("partner_benefit_from")
}

fn is_total(answers: &Table) -> bool {
    is_answered(answers) && !ticked(answers, "spending_by_category")
}

fn is_by_category(answers: &Table) -> bool {
    ticked(answers, "spending_by_category")
}

const BALANCE: &str = "$0";

/// The new-plan form's fields, the example's first and then every answer
/// in the order the wizard asks it.
pub const FIELDS: &[FieldSpec] = &[
    FieldSpec::choice("example", "Start from", Vocabulary::Example)
        .blank("My own answers")
        .help("An example household's plan to start from, or blank to answer for your own."),
    FieldSpec::choice("filing", "Filing status", Vocabulary::FilingStatus)
        .help("How you file your federal return. Married filing jointly adds a partner.")
        .shown_when(is_answered),
    FieldSpec::choice("stage", "Life stage", Vocabulary::LifeStage)
        .help("Whether you are still earning or already retired.")
        .shown_when(is_answered),
    FieldSpec::text("name", "Your name")
        .help("A first name is enough; it labels what is yours.")
        .shown_when(is_answered),
    FieldSpec::text("birth", "Birth year or date")
        .help("The year you were born, such as 1975, or the date, such as 1975-06-14, which times Social Security exactly.")
        .shown_when(is_answered),
    FieldSpec::text("partner_name", "Partner's name")
        .help("Your partner's first name.")
        .shown_when(is_joint),
    FieldSpec::text("partner_birth", "Partner's birth year or date")
        .help("The year your partner was born, or the date.")
        .shown_when(is_joint),
    FieldSpec::choice("state", "State", Vocabulary::ModeledState)
        .blank("Another state, federal tax only")
        .help("The state whose income tax you pay. Only the states listed have tax tables so far.")
        .shown_when(is_answered),
    FieldSpec::flag("has_workplace", "401(k), 403(b) or 457(b)")
        .help("A retirement plan through work.")
        .shown_when(is_answered),
    FieldSpec::flag("has_ira", "Traditional IRA")
        .help("Including rollover IRAs.")
        .shown_when(is_answered),
    FieldSpec::flag("has_roth", "Roth IRA")
        .help("Or a Roth 401(k).")
        .shown_when(is_answered),
    FieldSpec::flag("has_hsa", "Health savings account")
        .help("An HSA.")
        .shown_when(is_answered),
    FieldSpec::flag("has_brokerage", "Brokerage")
        .help("Taxable investments.")
        .shown_when(is_answered),
    FieldSpec::flag("has_cash", "Savings and checking")
        .help("Cash, CDs and money market.")
        .shown_when(is_answered),
    FieldSpec::money("workplace", "Your workplace plan")
        .defaults_to(BALANCE)
        .help("What your 401(k), 403(b) or 457(b) plans hold, added up.")
        .shown_when(has_workplace),
    FieldSpec::money("partner_workplace", "Partner's workplace plan")
        .defaults_to(BALANCE)
        .help("What your partner's workplace plans hold, added up.")
        .shown_when(joint_workplace),
    FieldSpec::rate("workplace_saving", "You put in")
        .defaults_to("0%")
        .help("The share of your salary you put in each year, before any match.")
        .shown_when(saves_at_work),
    FieldSpec::rate("partner_workplace_saving", "Your partner puts in")
        .defaults_to("0%")
        .help("The share of your partner's salary they put in each year.")
        .shown_when(partner_saves_at_work),
    FieldSpec::flag("has_match", "Your employer matches it")
        .help("Your employer adds to what you put in.")
        .shown_when(saves_at_work),
    FieldSpec::share("employer_match", "Share matched")
        .defaults_to("50%")
        .help("How much of what you put in your employer adds: 50% adds 50 cents a dollar.")
        .shown_when(is_matched),
    FieldSpec::rate("employer_match_up_to", "Matched up to")
        .defaults_to("6%")
        .help("The share of your salary the match stops at.")
        .shown_when(is_matched),
    FieldSpec::flag("partner_has_match", "Your partner's employer matches it")
        .help("Their employer adds to what they put in.")
        .shown_when(partner_saves_at_work),
    FieldSpec::share("partner_employer_match", "Partner's share matched")
        .defaults_to("50%")
        .help("How much of what your partner puts in their employer adds.")
        .shown_when(partner_is_matched),
    FieldSpec::rate("partner_employer_match_up_to", "Partner's match up to")
        .defaults_to("6%")
        .help("The share of your partner's salary their match stops at.")
        .shown_when(partner_is_matched),
    FieldSpec::money("ira", "Your traditional IRA")
        .defaults_to(BALANCE)
        .help("What your traditional and rollover IRAs hold, added up.")
        .shown_when(has_ira),
    FieldSpec::money("partner_ira", "Partner's traditional IRA")
        .defaults_to(BALANCE)
        .help("What your partner's traditional IRAs hold.")
        .shown_when(joint_ira),
    FieldSpec::money("roth", "Your Roth accounts")
        .defaults_to(BALANCE)
        .help("What your Roth IRAs and Roth 401(k)s hold, added up.")
        .shown_when(has_roth),
    FieldSpec::money("partner_roth", "Partner's Roth accounts")
        .defaults_to(BALANCE)
        .help("What your partner's Roth accounts hold.")
        .shown_when(joint_roth),
    FieldSpec::money("hsa", "Health savings account")
        .defaults_to(BALANCE)
        .help("What the household's HSAs hold.")
        .shown_when(has_hsa),
    FieldSpec::money("brokerage", "Brokerage")
        .defaults_to(BALANCE)
        .help("What the household's taxable investment accounts hold.")
        .shown_when(has_brokerage),
    FieldSpec::money("cash", "Savings and checking")
        .defaults_to(BALANCE)
        .help("Cash, CDs and money market, added up.")
        .shown_when(has_cash),
    FieldSpec::whole("retirement_age", "Retirement age")
        .help("The age you stop working, or stopped. Your salary ends that year.")
        .defaults_to("65")
        .shown_when(is_answered),
    FieldSpec::whole("partner_retirement_age", "Partner's retirement age")
        .help("The age your partner stops working, or stopped. Blank means the same age as you.")
        .blank("The same as yours")
        .shown_when(is_joint),
    FieldSpec::money("salary", "Salary")
        .help("What you earn per year before tax, or last earned, in today's dollars.")
        .shown_when(is_answered),
    FieldSpec::money("partner_salary", "Partner's salary")
        .help("What your partner earns per year before tax, or last earned, in today's dollars.")
        .shown_when(is_joint),
    FieldSpec::flag("has_pension", "A pension")
        .help("A defined-benefit pension from an employer or the government.")
        .shown_when(is_answered),
    FieldSpec::money("pension_amount", "Pension a year")
        .blank("None")
        .help("What it pays a year, in today's dollars.")
        .shown_when(has_pension),
    FieldSpec::whole("pension_age", "Pension starts at")
        .defaults_to("65")
        .help("The age it starts paying.")
        .shown_when(has_pension),
    FieldSpec::flag("partner_has_pension", "A pension for your partner")
        .help("A defined-benefit pension your partner expects.")
        .shown_when(is_joint),
    FieldSpec::money("partner_pension_amount", "Partner's pension a year")
        .blank("None")
        .help("What it pays a year, in today's dollars.")
        .shown_when(partner_has_pension),
    FieldSpec::whole("partner_pension_age", "Partner's pension starts at")
        .defaults_to("65")
        .help("The age your partner's pension starts paying.")
        .shown_when(partner_has_pension),
    FieldSpec::choice("benefit_from", "Social Security from", Vocabulary::BenefitFrom)
        .blank("An estimate from your salary")
        .help("Your statement from ssa.gov gives your benefit exactly. Until one is uploaded, it is estimated from your salary; a plan can import one later too.")
        .shown_when(is_answered),
    FieldSpec::money("social_security", "Social Security")
        .help("Your yearly benefit at the age you claim, from your statement: its monthly figure times 12.")
        .blank("Estimated from your salary")
        .shown_when(is_figure),
    FieldSpec::whole("working_since", "Working since")
        .help("The year you started working, which the estimate counts from.")
        .blank("The year you turned 22")
        .shown_when(is_estimated),
    FieldSpec::choice(
        "partner_benefit_from",
        "Partner's Social Security from",
        Vocabulary::BenefitFrom,
    )
    .blank("An estimate from their salary")
    .help("Your partner's own statement, the figure on it, or an estimate from their salary.")
    .shown_when(is_joint),
    FieldSpec::money("partner_social_security", "Partner's Social Security")
        .help("Your partner's yearly benefit at the age they claim.")
        .blank("Estimated from their salary")
        .shown_when(partner_is_figure),
    FieldSpec::whole("partner_working_since", "Partner's working since")
        .help("The year your partner started working.")
        .blank("The year they turned 22")
        .shown_when(partner_is_estimated),
    FieldSpec::whole("claim_age", "Claim age")
        .help("The age you start Social Security, from 62 to 70. Blank means 67.")
        .defaults_to("67")
        .shown_when(is_answered),
    FieldSpec::whole("partner_claim_age", "Partner's claim age")
        .help("The age your partner starts Social Security. Blank means 67.")
        .defaults_to("67")
        .shown_when(is_joint),
    FieldSpec::flag("spending_by_category", "By category")
        .help("Give it in five parts rather than one total.")
        .shown_when(is_answered),
    FieldSpec::money("spending", "Spending")
        .blank("70% of what you earn")
        .help("What the household spends a year, apart from tax and saving, in today's dollars.")
        .shown_when(is_total),
    FieldSpec::money("spending_home", "Home")
        .defaults_to(BALANCE)
        .help("Mortgage or rent, utilities and upkeep.")
        .shown_when(is_by_category),
    FieldSpec::money("spending_food", "Food")
        .defaults_to(BALANCE)
        .help("Groceries and eating out.")
        .shown_when(is_by_category),
    FieldSpec::money("spending_health", "Health")
        .defaults_to(BALANCE)
        .help("Premiums and what care costs.")
        .shown_when(is_by_category),
    FieldSpec::money("spending_transport", "Transport")
        .defaults_to(BALANCE)
        .help("Cars, fuel and transit.")
        .shown_when(is_by_category),
    FieldSpec::money("spending_other", "Everything else")
        .defaults_to(BALANCE)
        .help("Travel, gifts and the rest.")
        .shown_when(is_by_category),
];
