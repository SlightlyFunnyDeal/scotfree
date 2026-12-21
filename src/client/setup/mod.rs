//! A first plan from a household's basics, or from one of the examples:
//! the new-plan form's answers, its fields, and the plan they make.

pub mod examples;
mod fields;
pub mod generate;
#[cfg(test)]
mod generate_tests;
mod holdings;
pub mod statement;
pub mod steps;
#[cfg(test)]
mod steps_tests;

pub use examples::EXAMPLES;
pub use fields::FIELDS;
pub use steps::STEPS;
use steps::Step;

use crate::engine::params::TaxTables;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::engine::plan::{Dollars, FilingStatus, Plan, PlanDate};
use crate::engine::tax::{EARLIEST_CLAIM_AGE, LATEST_CREDIT_AGE};
use serde::Deserialize;
use toml::Table;

use crate::client::codec::from_table;
use crate::client::forms::ToolAnswers;

/// Where the household is in life. It decides only what the generated
/// plan is pre-filled with; every question is asked of everyone.
#[derive(Clone, Copy, PartialEq, Eq, Default, Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum LifeStage {
    /// Earning, and retiring at an age still ahead.
    #[default]
    Working,
    /// Retired already: no salary, and benefits from the first year.
    Retired,
}

impl LifeStage {
    /// Every stage, in the order the form offers them.
    pub const ALL: &'static [Self] = &[Self::Working, Self::Retired];

    /// The stage as the form spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Retired => "retired",
        }
    }

    /// The stage as the form shows it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Retired => "Retired",
        }
    }
}

/// Where a person's Social Security benefit comes from where it is not
/// estimated from their salary.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum BenefitFrom {
    /// Their statement's earnings record.
    Statement,
    /// The figure their statement shows.
    Figure,
}

impl BenefitFrom {
    /// Every source, in the order the form offers them.
    pub const ALL: &'static [Self] = &[Self::Statement, Self::Figure];

    /// The source as the form spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Statement => "statement",
            Self::Figure => "figure",
        }
    }

    /// The source as the form shows it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Statement => "Your statement, uploaded",
            Self::Figure => "The figure on your statement",
        }
    }
}

/// When someone was born, as the form takes it: the year alone, or the
/// date where they give it.
#[derive(Clone, Copy, Deserialize)]
#[serde(
    untagged,
    expecting = "a birth date is a year, such as 1975, or a date, such as 1975-06-14"
)]
enum Born {
    Year(i16),
    Date(PlanDate),
}

impl Born {
    fn year(self) -> i16 {
        match self {
            Self::Year(year) => year,
            Self::Date(date) => date.year(),
        }
    }
}

/// The answers as the form holds them. Every one is optional because a
/// form is answered a field at a time, and the generator fills what was
/// left blank.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
pub struct SetupAnswers {
    example: Option<String>,
    filing: Option<FilingStatus>,
    stage: Option<LifeStage>,
    name: Option<String>,
    birth: Option<Born>,
    partner_name: Option<String>,
    partner_birth: Option<Born>,
    state: Option<String>,
    has_workplace: Option<bool>,
    has_ira: Option<bool>,
    has_roth: Option<bool>,
    has_hsa: Option<bool>,
    has_brokerage: Option<bool>,
    has_cash: Option<bool>,
    workplace: Option<Dollars>,
    partner_workplace: Option<Dollars>,
    workplace_saving: Option<f64>,
    partner_workplace_saving: Option<f64>,
    has_match: Option<bool>,
    employer_match: Option<f64>,
    employer_match_up_to: Option<f64>,
    partner_has_match: Option<bool>,
    partner_employer_match: Option<f64>,
    partner_employer_match_up_to: Option<f64>,
    ira: Option<Dollars>,
    partner_ira: Option<Dollars>,
    roth: Option<Dollars>,
    partner_roth: Option<Dollars>,
    hsa: Option<Dollars>,
    brokerage: Option<Dollars>,
    cash: Option<Dollars>,
    retirement_age: Option<u8>,
    partner_retirement_age: Option<u8>,
    salary: Option<Dollars>,
    partner_salary: Option<Dollars>,
    has_pension: Option<bool>,
    pension_amount: Option<Dollars>,
    pension_age: Option<u8>,
    partner_has_pension: Option<bool>,
    partner_pension_amount: Option<Dollars>,
    partner_pension_age: Option<u8>,
    benefit_from: Option<BenefitFrom>,
    social_security: Option<Dollars>,
    working_since: Option<i16>,
    partner_benefit_from: Option<BenefitFrom>,
    partner_social_security: Option<Dollars>,
    partner_working_since: Option<i16>,
    /// The earnings record a statement read, which no field shows.
    earnings: Option<BTreeMap<i16, Dollars>>,
    partner_earnings: Option<BTreeMap<i16, Dollars>>,
    claim_age: Option<u8>,
    partner_claim_age: Option<u8>,
    spending_by_category: Option<bool>,
    spending: Option<Dollars>,
    spending_home: Option<Dollars>,
    spending_food: Option<Dollars>,
    spending_health: Option<Dollars>,
    spending_transport: Option<Dollars>,
    spending_other: Option<Dollars>,
}

/// One person's answers, so the two are asked and read the same way.
struct Answered<'a> {
    name: Option<&'a str>,
    born: Option<Born>,
    retirement_age: Option<u8>,
    working_since: Option<i16>,
    salary: Option<Dollars>,
    social_security: Option<Dollars>,
    /// The record a statement read, where the statement is the benefit's
    /// source.
    earnings: Option<&'a BTreeMap<i16, Dollars>>,
    claim_age: Option<u8>,
    held: Held,
}

/// What one person holds and saves, and the pension they expect.
#[derive(Clone, Copy, Default)]
struct Held {
    workplace: Option<Dollars>,
    saving: Option<f64>,
    /// The share matched and the share of salary it stops at.
    matched: Option<(f64, f64)>,
    ira: Option<Dollars>,
    roth: Option<Dollars>,
    /// What the pension pays a year and the age it starts.
    pension: Option<(Dollars, u8)>,
}

/// A match the answers leave blank: half of what goes in, up to 6% of
/// salary.
const MATCH: (f64, f64) = (0.5, 0.06);
const PENSION_AGE: u8 = 65;

/// The ages Social Security can be claimed at.
const CLAIM_AGES: RangeInclusive<i16> = EARLIEST_CLAIM_AGE..=LATEST_CREDIT_AGE;

impl SetupAnswers {
    fn filing(&self) -> FilingStatus {
        self.filing.unwrap_or(FilingStatus::Single)
    }

    fn stage(&self) -> LifeStage {
        self.stage.unwrap_or_default()
    }

    /// Why no plan starting `start_year` can be made of the answers: who is
    /// born after it starts or past its end, or claims at an age no one can.
    fn refusal(&self, start_year: i16) -> Option<String> {
        let born = start_year - i16::from(HORIZON_AGE) + 1..=start_year - 1;
        let refused = |whose: &str, birth: Option<Born>, claim: Option<u8>| {
            let year = birth.map(Born::year);
            within(whose, "birth year", year, &born)
                .or_else(|| within(whose, "claim age", claim.map(i16::from), &CLAIM_AGES))
        };
        refused("your", self.birth, self.claim_age).or_else(|| {
            let is_joint = self.filing() == FilingStatus::MarriedJoint;
            let refused = refused("your partner's", self.partner_birth, self.partner_claim_age);
            refused.filter(|_| is_joint)
        })
    }

    fn first(&self) -> Answered<'_> {
        let workplace = is(self.has_workplace);
        Answered {
            name: self.name.as_deref(),
            born: self.birth,
            retirement_age: self.retirement_age,
            working_since: self.working_since,
            salary: self.salary,
            social_security: stated(self.benefit_from, self.social_security),
            earnings: read(self.benefit_from, self.earnings.as_ref()),
            claim_age: self.claim_age,
            held: Held {
                workplace: workplace.then(|| self.workplace.unwrap_or_default()),
                saving: workplace.then_some(self.workplace_saving).flatten(),
                matched: matched(
                    workplace && is(self.has_match),
                    self.employer_match,
                    self.employer_match_up_to,
                ),
                ira: is(self.has_ira).then(|| self.ira.unwrap_or_default()),
                roth: is(self.has_roth).then(|| self.roth.unwrap_or_default()),
                pension: pension(self.has_pension, self.pension_amount, self.pension_age),
            },
        }
    }

    /// The partner's answers, whose accounts are written only where given a
    /// balance (or, for the workplace plan, a saving rate), so a household
    /// with one IRA does not get an empty one for the partner.
    fn partner(&self) -> Answered<'_> {
        let workplace = is(self.has_workplace);
        let saving = self.partner_workplace_saving;
        Answered {
            name: self.partner_name.as_deref(),
            born: self.partner_birth,
            retirement_age: self.partner_retirement_age,
            working_since: self.partner_working_since,
            salary: self.partner_salary,
            social_security: stated(self.partner_benefit_from, self.partner_social_security),
            earnings: read(self.partner_benefit_from, self.partner_earnings.as_ref()),
            claim_age: self.partner_claim_age,
            held: Held {
                workplace: workplace
                    .then(|| self.partner_workplace.unwrap_or_default())
                    .filter(|balance| *balance > 0 || saving > Some(0.0)),
                saving: workplace.then_some(saving).flatten(),
                matched: matched(
                    workplace && is(self.partner_has_match),
                    self.partner_employer_match,
                    self.partner_employer_match_up_to,
                ),
                ira: is(self.has_ira).then_some(self.partner_ira).flatten(),
                roth: is(self.has_roth).then_some(self.partner_roth).flatten(),
                pension: pension(
                    self.partner_has_pension,
                    self.partner_pension_amount,
                    self.partner_pension_age,
                ),
            },
        }
    }
}

/// Why `value`, what `whose` answer `named` holds, is not `within` its
/// range, where it is not.
fn within(
    whose: &str,
    named: &str,
    value: Option<i16>,
    within: &RangeInclusive<i16>,
) -> Option<String> {
    let value = value.filter(|value| !within.contains(value))?;
    let (from, to) = (within.start(), within.end());
    Some(format!(
        "{whose} {named} is from {from} to {to}, not {value}"
    ))
}

/// Whether a flag the form holds is ticked.
pub(super) fn is(flag: Option<bool>) -> bool {
    flag == Some(true)
}

/// The share matched and the share of salary it stops at, where there is a
/// match, each a blank read as the usual match's.
fn matched(has: bool, rate: Option<f64>, up_to: Option<f64>) -> Option<(f64, f64)> {
    let (usual_rate, usual_up_to) = MATCH;
    has.then(|| (rate.unwrap_or(usual_rate), up_to.unwrap_or(usual_up_to)))
}

/// What a pension pays a year and the age it starts, where there is one.
fn pension(has: Option<bool>, amount: Option<Dollars>, age: Option<u8>) -> Option<(Dollars, u8)> {
    let amount = amount.filter(|_| is(has))?;
    Some((amount, age.unwrap_or(PENSION_AGE)))
}

/// A typed benefit counts only where the figure is the source picked, so
/// one left behind by a switch to another is not used.
fn stated(from: Option<BenefitFrom>, figure: Option<Dollars>) -> Option<Dollars> {
    figure.filter(|_| from == Some(BenefitFrom::Figure))
}

/// A statement's record counts where the statement is the source picked
/// and it holds a year.
fn read(
    from: Option<BenefitFrom>,
    record: Option<&BTreeMap<i16, Dollars>>,
) -> Option<&BTreeMap<i16, Dollars>> {
    record.filter(|record| !record.is_empty() && from == Some(BenefitFrom::Statement))
}

impl ToolAnswers for SetupAnswers {
    const SLOT: &'static str = "new-plan";
}

/// The answers a form starts from: the filing status and life stage that
/// blank ones make a plan with, stated so that they read as what they are.
#[must_use]
pub fn starting_answers() -> Table {
    let blank = SetupAnswers::default();
    let mut answers = Table::new();
    answers.insert("filing".to_owned(), blank.filing().as_str().into());
    answers.insert("stage".to_owned(), blank.stage().as_str().into());
    answers
}

/// Why the `answers` to `step` make no plan starting `start_year`, where
/// they read but do not.
#[must_use]
pub fn refusal(answers: &Table, step: &Step, start_year: i16) -> Option<String> {
    let mut asked = answers.clone();
    // Whether a partner's answers count hangs on the filing status.
    asked.retain(|key, _| key == "filing" || step.keys.contains(&key));
    let asked = from_table::<SetupAnswers>(asked).ok()?;
    asked.refusal(start_year)
}

/// The `answers` that read, and why the first that does not is left out: a
/// step may be left with one half typed.
#[must_use]
pub fn readable(answers: Table) -> (Table, Option<String>) {
    let mut refused = None;
    let mut held = Table::new();
    for (key, value) in answers {
        let alone = Table::from_iter([(key.clone(), value.clone())]);
        match from_table::<SetupAnswers>(alone) {
            Ok(_) => {
                held.insert(key, value);
            }
            Err(reason) => refused = refused.or(Some(reason)),
        }
    }
    (held, refused)
}

/// The plan the new-plan form's `answers` make, starting `start_year`: the
/// example they name, beside the name it is offered under, or one built
/// from the household they describe.
///
/// # Errors
///
/// Where the answers do not read or are out of range, or the plan they make
/// does not read.
pub fn compose(
    answers: Table,
    start_year: i16,
    tables: &TaxTables,
) -> Result<(Plan, Option<&'static str>), String> {
    let answers = from_table::<SetupAnswers>(answers)?;
    match answers.example.as_deref().and_then(examples::named) {
        Some(&(file, _, text)) => Plan::from_toml_str(text)
            .map(|plan| (plan, Some(file)))
            .map_err(|error| format!("{file}: {error}")),
        None => match answers.refusal(start_year) {
            Some(reason) => Err(reason),
            None => generate::plan(&answers, start_year, tables).map(|plan| (plan, None)),
        },
    }
}

/// The account a household starts with, which is also where unspent
/// income sweeps.
pub(crate) const CASH_ID: &str = "cash";

/// The age every starting plan runs to.
pub(crate) const HORIZON_AGE: u8 = 95;

/// The inflation every starting plan assumes.
pub(crate) const INFLATION: f64 = 0.025;

/// The smallest plan that validates: one person and the cash account
/// surplus lands in, starting `start_year`.
#[must_use]
pub fn blank_plan(start_year: i16) -> String {
    format!(
        r#"schema = 1

[plan]
start_year = {start_year}
horizon_age = {HORIZON_AGE}
inflation = {INFLATION}

[household]
filing = "single"

[[household.people]]
id = "me"
birth = 1970-07-02

[[accounts]]
id = "{CASH_ID}"
kind = "cash"
owner = "me"
balance = 0
"#
    )
}
