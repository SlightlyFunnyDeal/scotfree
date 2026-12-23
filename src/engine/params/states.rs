//! A state's income tax table, as a year's parameters hold it.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use super::{Bracket, PerStatus, PhaseOut};
use crate::engine::plan::Dollars;

/// One state's income tax. A state with no income tax is an empty table,
/// which is not the same as a state with none: that one is not modeled.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a key a table states or leaves out"
)]
pub struct StateParams {
    /// Standard deduction by filing status.
    pub deduction: PerStatus<Dollars>,
    /// Deductions the law has already set for years after the table's own; the
    /// latest that has begun is the year's `deduction`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deduction_later: Vec<DeductionStep>,
    /// Brackets by filing status, walked as the federal ones are.
    pub brackets: PerStatus<Vec<Bracket>>,
    /// Whether the federally taxable share of Social Security is taxed, but
    /// for what an exclusion leaves out of it.
    pub taxes_social_security: bool,
    /// What the state leaves untaxed, a person at a time. Each applies in
    /// turn, to what the ones before it left.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exclusions: Vec<Exclusion>,
    /// Whether what a person pays into a tax-deferred account is taxed in
    /// the year it is paid, a deducted traditional IRA contribution with it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub taxes_deferrals: bool,
    /// Set where the law fixes the deduction in nominal dollars, so that it
    /// is not inflated past the last known year.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deduction_unindexed: bool,
    /// What each person adds to the deduction from the year they reach 65,
    /// in nominal dollars unless `deduction_at_65_indexed`.
    #[serde(skip_serializing_if = "crate::engine::plan::is_default")]
    pub deduction_at_65: PerStatus<Dollars>,
    /// Set where the law indexes what 65 adds to the deduction, so that it is
    /// inflated past the last known year.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deduction_at_65_indexed: bool,
    /// The federal AGI above which there is no deduction, in nominal
    /// dollars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deduction_until_agi: Option<PerStatus<Dollars>>,
    /// How what `deduction_phase_out_of` names falls to `deduction_at_least`
    /// as income rises.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deduction_phase_out: Option<IncomeTest>,
    /// Which part of the deduction its phase-out takes.
    #[serde(skip_serializing_if = "crate::engine::plan::is_default")]
    pub deduction_phase_out_of: PhasedDeduction,
    /// What is left of the deduction once its phase-out has taken all it
    /// takes; inflated as the deduction is.
    #[serde(skip_serializing_if = "crate::engine::plan::is_default")]
    pub deduction_at_least: PerStatus<Dollars>,
    /// The share of long-term gains left untaxed.
    #[serde(skip_serializing_if = "crate::engine::plan::is_default")]
    pub gains_untaxed: f64,
    /// Brackets for long-term gains alone, stacked on the rest of the taxable
    /// income; gains are taxed as the rest where there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gains_brackets: Option<PerStatus<Vec<Bracket>>>,
    /// The federal income tax the state lets be subtracted from income.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub federal_tax_subtraction: Option<FederalTaxSubtraction>,
    /// The credit against its tax the state gives for each person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemption_credit: Option<ExemptionCredit>,
    /// The tax the state levies on long-term gains apart from income.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gains_excise: Option<GainsExcise>,
}

/// A state's deduction from a year on, in the dollars of the table's year and
/// inflated from then as the deduction is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct DeductionStep {
    /// The first year it applies.
    pub from: i16,
    /// The deduction by filing status.
    pub deduction: PerStatus<Dollars>,
}

/// The part of a deduction that a phase-out takes.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum PhasedDeduction {
    /// All of it.
    #[default]
    Whole,
    /// All but what 65 adds to it.
    #[serde(rename = "all-but-at-65")]
    AllButAt65,
    /// What 65 adds to it alone.
    #[serde(rename = "at-65")]
    At65,
}

/// Something lost as the household's income rises.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct IncomeTest {
    /// How it is lost.
    pub loss: IncomeLoss,
    /// The income tested.
    #[serde(default, skip_serializing_if = "crate::engine::plan::is_default")]
    pub income: TestedIncome,
    /// Set where the law fixes the incomes in nominal dollars, so that they
    /// are not inflated past the last known year.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unindexed: bool,
}

/// The income of the household's an [`IncomeTest`] reads.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum TestedIncome {
    /// The federal AGI.
    #[default]
    Agi,
    /// The federal AGI without the taxable share of Social Security.
    AgiLessSocialSecurity,
    /// The state's own: what its exclusions, or for one of them those before
    /// it, have left to tax.
    State,
}

/// How something is lost as income rises.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum IncomeLoss {
    /// Evenly across a band: whole at `from` itself and gone at `to`, or
    /// gone a dollar past them where they are the same.
    Band(PerStatus<PhaseOut>),
    /// A step at a time, lowest income first; whole up to the first.
    Steps(PerStatus<Vec<IncomeStep>>),
}

/// The share of something kept above an income.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IncomeStep {
    /// The income above which it applies.
    pub over: Dollars,
    /// The share kept, until the next step.
    pub kept: f64,
}

/// Federal income tax subtracted from a state's income: all of it, or up to
/// a cap the federal AGI steps down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct FederalTaxSubtraction {
    /// The most that is subtracted; none subtracts it all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<Dollars>,
    /// How many equal parts the cap is lost in.
    #[serde(default = "one_step")]
    pub steps: NonZeroU32,
    /// The federal AGI the cap is lost across, in nominal dollars: a part at
    /// `from` itself, and a part more at each even step up to `to`, where
    /// the last goes. None never loses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_out: Option<PerStatus<PhaseOut>>,
}

const fn one_step() -> NonZeroU32 {
    NonZeroU32::MIN
}

/// A credit against a state's tax for each person, never refunded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ExemptionCredit {
    /// The credit for each person.
    #[serde(default, skip_serializing_if = "crate::engine::plan::is_default")]
    pub per_person: Dollars,
    /// What each person adds to it from the year they reach 65, in nominal
    /// dollars unless `at_65_indexed`.
    #[serde(default, skip_serializing_if = "crate::engine::plan::is_default")]
    pub at_65: Dollars,
    /// Set where the law indexes `at-65`, so that it is inflated past the
    /// last known year.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_65_indexed: bool,
    /// The federal AGI above which there is no credit, in nominal dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_agi: Option<PerStatus<Dollars>>,
    /// How the credit is lost as income rises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_out: Option<IncomeTest>,
    /// Set where the law fixes `per-person` in nominal dollars, so that it
    /// is not inflated past the last known year.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unindexed: bool,
}

/// A tax on the household's long-term gains, whatever its filing status.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct GainsExcise {
    /// The gains left untaxed.
    pub deduction: Dollars,
    /// Brackets over the gains beyond the deduction.
    pub brackets: Vec<Bracket>,
}

/// Sources of income a state leaves untaxed, whole or in part, for each
/// person old enough.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Exclusion {
    /// The sources left untaxed.
    pub sources: Vec<Source>,
    /// The age, in years, from which they are: throughout the calendar year
    /// it is reached, and after. None leaves them untaxed at any age.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_age: Option<f64>,
    /// The first year it applies, where that is still to come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_year: Option<i16>,
    /// The most left untaxed for each person, across all the sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<PerStatus<Dollars>>,
    /// Whether a couple's caps are one between them, whoever holds the
    /// income; only those old enough bring theirs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pooled: bool,
    /// Whether the person's Social Security benefit, taxable or not, comes
    /// off the cap.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub less_social_security: bool,
    /// How what is left untaxed is lost as income rises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_out: Option<IncomeTest>,
    /// Set where the law fixes the cap in nominal dollars, so that it is not
    /// inflated past the last known year.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unindexed: bool,
}

/// Where a dollar of taxable income came from, as a state's table names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    /// Salary, less what the employee paid into an HSA before tax.
    Wages,
    /// Pension income.
    Pension,
    /// What a retirement account pays out that the federal early-withdrawal
    /// penalty does not reach. An exclusion naming it reaches a workplace
    /// plan's too.
    Distribution,
    /// The same from a workplace plan - a 401(k), 403(b), 457(b) or 414(k) -
    /// and not from an IRA.
    WorkplaceDistribution,
    /// What a retirement account pays out that it does.
    EarlyDistribution,
    /// The taxed part of a Roth conversion.
    Conversion,
    /// Rental, annuity, net self-employment and other income, and what an
    /// HSA pays beyond medical spending.
    Other,
    /// The person's part of the household's taxable Social Security.
    SocialSecurity,
    /// The household's long-term gains the state would tax, shared evenly.
    Gains,
}

impl Source {
    /// Every source, in the order the schema declares them.
    pub const ALL: &'static [Self] = &[
        Self::Wages,
        Self::Pension,
        Self::Distribution,
        Self::WorkplaceDistribution,
        Self::EarlyDistribution,
        Self::Conversion,
        Self::Other,
        Self::SocialSecurity,
        Self::Gains,
    ];

    /// The source as a parameter file spells it.
    #[cfg(test)]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wages => "wages",
            Self::Pension => "pension",
            Self::Distribution => "distribution",
            Self::WorkplaceDistribution => "workplace-distribution",
            Self::EarlyDistribution => "early-distribution",
            Self::Conversion => "conversion",
            Self::Other => "other",
            Self::SocialSecurity => "social-security",
            Self::Gains => "gains",
        }
    }
}
