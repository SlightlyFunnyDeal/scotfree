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

pub use examples::EXAMPLES;
pub use fields::FIELDS;
pub use steps::STEPS;

use crate::engine::params::TaxTables;
use std::collections::BTreeMap;

use crate::engine::plan::{Dollars, FilingStatus, Plan, PlanDate};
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

/// The benefit's source as the form keeps it when read from a statement.
pub const STATEMENT: &str = "statement";
/// The benefit's source as the form keeps it when typed.
pub const FIGURE: &str = "figure";

/// Each source a benefit may be taken from, beside the words it is offered
/// under; blank is an estimate from salary.
pub const BENEFIT_SOURCES: &[(&str, &str)] = &[
    (STATEMENT, "Your statement, uploaded"),
    (FIGURE, "The figure on your statement"),
];

/// When someone was born, as the form takes it: the year alone, or the
/// date where they give it.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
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

impl SetupAnswers {
    fn filing(&self) -> FilingStatus {
        self.filing.unwrap_or(FilingStatus::Single)
    }

    fn stage(&self) -> LifeStage {
        self.stage.unwrap_or_default()
    }

    fn first(&self) -> Answered<'_> {
        let ticked = |flag: Option<bool>| flag == Some(true);
        let workplace = ticked(self.has_workplace);
        Answered {
            name: self.name.as_deref(),
            born: self.birth,
            retirement_age: self.retirement_age,
            working_since: self.working_since,
            salary: self.salary,
            social_security: Self::stated(self.benefit_from, self.social_security),
            earnings: Self::read(self.benefit_from, self.earnings.as_ref()),
            claim_age: self.claim_age,
            held: Held {
                workplace: workplace.then(|| self.workplace.unwrap_or_default()),
                saving: workplace.then_some(self.workplace_saving).flatten(),
                matched: (workplace && ticked(self.has_match)).then(|| {
                    let (rate, up_to) = MATCH;
                    let rate = self.employer_match.unwrap_or(rate);
                    (rate, self.employer_match_up_to.unwrap_or(up_to))
                }),
                ira: ticked(self.has_ira).then(|| self.ira.unwrap_or_default()),
                roth: ticked(self.has_roth).then(|| self.roth.unwrap_or_default()),
                pension: ticked(self.has_pension)
                    .then_some(self.pension_amount)
                    .flatten()
                    .map(|amount| (amount, self.pension_age.unwrap_or(PENSION_AGE))),
            },
        }
    }

    fn partner(&self) -> Answered<'_> {
        let ticked = |flag: Option<bool>| flag == Some(true);
        let workplace = ticked(self.has_workplace);
        Answered {
            name: self.partner_name.as_deref(),
            born: self.partner_birth,
            retirement_age: self.partner_retirement_age,
            working_since: self.partner_working_since,
            salary: self.partner_salary,
            social_security: Self::stated(self.partner_benefit_from, self.partner_social_security),
            earnings: Self::read(self.partner_benefit_from, self.partner_earnings.as_ref()),
            claim_age: self.partner_claim_age,
            held: Held {
                workplace: workplace
                    .then(|| self.partner_workplace.unwrap_or_default())
                    .filter(|balance| *balance > 0 || self.partner_workplace_saving > Some(0.0)),
                saving: workplace.then_some(self.partner_workplace_saving).flatten(),
                matched: (workplace && ticked(self.partner_has_match)).then(|| {
                    let (rate, up_to) = MATCH;
                    let rate = self.partner_employer_match.unwrap_or(rate);
                    (rate, self.partner_employer_match_up_to.unwrap_or(up_to))
                }),
                ira: ticked(self.has_ira).then_some(self.partner_ira).flatten(),
                roth: ticked(self.has_roth).then_some(self.partner_roth).flatten(),
                pension: ticked(self.partner_has_pension)
                    .then_some(self.partner_pension_amount)
                    .flatten()
                    .map(|amount| (amount, self.partner_pension_age.unwrap_or(PENSION_AGE))),
            },
        }
    }

    /// A typed benefit counts where it is the source picked, or where no
    /// source is: a form that asks no source, as the terminal's does not
    /// have to, still takes the figure.
    const fn stated(from: Option<BenefitFrom>, figure: Option<Dollars>) -> Option<Dollars> {
        match from {
            Some(BenefitFrom::Figure) | None => figure,
            Some(BenefitFrom::Statement) => None,
        }
    }

    /// A statement's record counts where the statement is the source
    /// picked and it holds a year.
    fn read(
        from: Option<BenefitFrom>,
        record: Option<&BTreeMap<i16, Dollars>>,
    ) -> Option<&BTreeMap<i16, Dollars>> {
        let record = record.filter(|record| !record.is_empty());
        record.filter(|_| from == Some(BenefitFrom::Statement))
    }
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

/// The plan the new-plan form's `answers` make, starting `start_year`: the
/// example they name, beside the name it is offered under, or one built
/// from the household they describe.
///
/// # Errors
///
/// Where the answers do not read, or the plan they make does not.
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
        None => generate::plan(&answers, start_year, tables).map(|plan| (plan, None)),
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
