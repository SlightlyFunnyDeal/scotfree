//! A state's tax as sections of a year's tables: its deduction and what it
//! adjusts it by, what it leaves untaxed, its brackets, and its excise on
//! gains.

use crate::engine::params::PerStatus;
use crate::engine::params::{
    Exclusion, ExemptionCredit, FederalTaxSubtraction, GainsExcise, IncomeLoss, IncomeTest,
    PhasedDeduction, Source, StateParams, TaxParams, TestedIncome,
};
use crate::engine::plan::{Dollars, FilingStatus};

use super::{
    ABROAD, BRACKET_COLUMNS, LABELLED_COLUMNS, TaxSection, brackets, labelled, noted, phase_out,
    section, state_name,
};
use crate::client::table::{money, rate};

pub(super) const NO_INCOME_TAX: &str = "This state has no income tax.";
pub(super) const STATE_TITLE: &str = "State income tax";
const UNTAXED: &str = "Untaxed";
const DEFERRALS: &str = "Retirement contributions";
const DEDUCTION_AT_65: &str = "More deduction for each person from 65";
const DEDUCTION_UNTIL: &str = "No deduction over AGI of";
const DEDUCTION_PHASE_OUT: &str = "Deduction phase-out";
const DEDUCTION_AT_LEAST: &str = "Deduction never less than";
const GAINS_UNTAXED: &str = "Long-term gains left untaxed";
const SUBTRACTION: &str = "Federal tax subtracted, up to";
const SUBTRACTION_WHOLE: &str = "Federal tax subtracted";
const SUBTRACTION_BAND: &str = "Subtraction phase-out (AGI)";
const CREDIT: &str = "Credit for each person";
const CREDIT_UNTIL: &str = "No credit over AGI of";
const CREDIT_PHASE_OUT: &str = "Credit phase-out";
const CREDIT_AT_65: &str = "More credit for each person from 65";
const HALF_A_YEAR: f64 = 0.5;

pub(super) fn state_sections(
    params: &TaxParams,
    status: FilingStatus,
    state: Option<&str>,
    year: i16,
) -> Vec<TaxSection> {
    let Some(code) = state else {
        let note = format!("The plan lives in {ABROAD} in {year}, so it owes no state tax.");
        return vec![noted(STATE_TITLE, note)];
    };
    let name = state_name(code);
    let Some(table) = params.states.get(code) else {
        return vec![noted(
            STATE_TITLE,
            format!("{name}'s income tax is not modeled."),
        )];
    };
    let title = format!("{name} income tax");
    let state_brackets = table.brackets.for_status(status);
    let bracket_title = format!("{name} brackets");
    let bracketed = if state_brackets.is_empty() {
        noted(&bracket_title, NO_INCOME_TAX.to_owned())
    } else {
        section(&bracket_title, &BRACKET_COLUMNS, brackets(state_brackets))
    };
    let rows = income_rows(table, status);
    let mut sections = vec![section(&title, &LABELLED_COLUMNS, rows), bracketed];
    if let Some(own) = &table.gains_brackets {
        let title = format!("{name} brackets for long-term gains");
        let rows = brackets(own.for_status(status));
        sections.push(section(&title, &BRACKET_COLUMNS, rows));
    }
    if let Some(excise) = &table.gains_excise {
        let title = format!("{name} excise on long-term gains");
        sections.push(section(&title, &LABELLED_COLUMNS, excise_rows(excise)));
    }
    sections
}

fn income_rows(table: &StateParams, status: FilingStatus) -> Vec<Vec<String>> {
    let taxes_benefits = if table.taxes_social_security {
        "Yes"
    } else {
        "No"
    };
    let of = |amounts: PerStatus<Dollars>| money(amounts.get(status));
    let mut rows = vec![labelled("Standard deduction", of(table.deduction))];
    if table.deduction_at_65.get(status) > 0 {
        rows.push(labelled(DEDUCTION_AT_65, of(table.deduction_at_65)));
    }
    if let Some(limit) = table.deduction_until_agi {
        rows.push(labelled(DEDUCTION_UNTIL, of(limit)));
    }
    if let Some(test) = &table.deduction_phase_out {
        let of = match table.deduction_phase_out_of {
            PhasedDeduction::Whole => "",
            PhasedDeduction::AllButAt65 => ", but for what 65 adds",
            PhasedDeduction::At65 => ", what 65 adds alone",
        };
        let said = format!("{}{of}", test_said(test, status));
        rows.push(labelled(DEDUCTION_PHASE_OUT, said));
    }
    if table.deduction_at_least.get(status) > 0 {
        rows.push(labelled(DEDUCTION_AT_LEAST, of(table.deduction_at_least)));
    }
    if let Some(subtraction) = &table.federal_tax_subtraction {
        rows.extend(subtraction_rows(subtraction, status));
    }
    if let Some(credit) = &table.exemption_credit {
        rows.extend(credit_rows(credit, status));
    }
    rows.push(labelled("Taxes Social Security", taxes_benefits.to_owned()));
    let untaxed = table.exclusions.iter();
    rows.extend(untaxed.flat_map(|exclusion| untaxed_rows(exclusion, status)));
    let fixed = table.brackets.for_status(status).iter();
    rows.extend(fixed.filter(|bracket| bracket.fixed > 0).map(|bracket| {
        let label = format!("Owed once taxable income passes {}", money(bracket.over));
        labelled(&label, money(bracket.fixed))
    }));
    if table.gains_untaxed > 0.0 {
        rows.push(labelled(GAINS_UNTAXED, rate(table.gains_untaxed)));
    }
    if table.taxes_deferrals {
        rows.push(labelled(DEFERRALS, "Taxed when paid in".to_owned()));
    }
    rows
}

fn subtraction_rows(
    subtraction: &FederalTaxSubtraction,
    status: FilingStatus,
) -> impl Iterator<Item = Vec<String>> {
    let most = subtraction.cap.map_or_else(
        || labelled(SUBTRACTION_WHOLE, "All of it".to_owned()),
        |cap| labelled(SUBTRACTION, money(cap)),
    );
    let band = subtraction
        .phase_out
        .map(|bands| labelled(SUBTRACTION_BAND, phase_out(bands.get(status))));
    std::iter::once(most).chain(band)
}

/// How something is lost as income rises: across a band, above one income, or
/// what is kept above each of several.
fn test_said(test: &IncomeTest, status: FilingStatus) -> String {
    let income = match test.income {
        TestedIncome::Agi => "AGI",
        TestedIncome::AgiLessSocialSecurity => "AGI without Social Security",
        TestedIncome::State => "the income the state taxes",
    };
    match &test.loss {
        IncomeLoss::Band(bands) => {
            let band = bands.get(status);
            if band.from == band.to {
                format!("none over {} of {income}", money(band.from))
            } else {
                format!("lost over {} of {income}", phase_out(band))
            }
        }
        IncomeLoss::Steps(steps) => {
            let steps = steps.for_status(status).iter();
            let kept = steps.map(|step| format!("{} over {}", rate(step.kept), money(step.over)));
            format!("{} of {income}", kept.collect::<Vec<_>>().join(", "))
        }
    }
}

fn credit_rows(credit: &ExemptionCredit, status: FilingStatus) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    if credit.per_person > 0 {
        rows.push(labelled(CREDIT, money(credit.per_person)));
    }
    if let Some(limit) = credit.until_agi {
        rows.push(labelled(CREDIT_UNTIL, money(limit.get(status))));
    }
    if let Some(test) = &credit.phase_out {
        rows.push(labelled(CREDIT_PHASE_OUT, test_said(test, status)));
    }
    if credit.at_65 > 0 {
        rows.push(labelled(CREDIT_AT_65, money(credit.at_65)));
    }
    rows
}

fn excise_rows(excise: &GainsExcise) -> Vec<Vec<String>> {
    let floors = excise.brackets.iter().map(|bracket| {
        let label = format!("Rate on taxed gains over {}", money(bracket.over));
        labelled(&label, rate(bracket.rate))
    });
    let untaxed = labelled("Gains left untaxed", money(excise.deduction));
    std::iter::once(untaxed).chain(floors).collect()
}

/// A row for each source the exclusion leaves untaxed, saying how much, from
/// what age and to what income; one row for them all where they share a cap.
fn untaxed_rows(exclusion: &Exclusion, status: FilingStatus) -> Vec<Vec<String>> {
    let untaxed = untaxed_said(exclusion, status);
    let names = exclusion.sources.iter().map(|&source| source_name(source));
    if exclusion.cap.is_some() {
        let names: Vec<&str> = names.collect();
        return vec![labelled(&names.join("; "), untaxed)];
    }
    names.map(|name| labelled(name, untaxed.clone())).collect()
}

fn untaxed_said(exclusion: &Exclusion, status: FilingStatus) -> String {
    let less = if exclusion.less_social_security {
        ", less their Social Security"
    } else {
        ""
    };
    let shared = if exclusion.pooled {
        ", shared by a couple"
    } else {
        ""
    };
    let cap = exclusion.cap.map_or_else(String::new, |cap| {
        format!(" up to {} a person{shared}{less}", money(cap.get(status)))
    });
    let age = exclusion
        .from_age
        .map_or_else(String::new, |age| format!(" from {}", age_name(age)));
    let test = (exclusion.phase_out.as_ref())
        .map_or_else(String::new, |test| format!(", {}", test_said(test, status)));
    let year = exclusion
        .from_year
        .map_or_else(String::new, |year| format!(", starting in {year}"));
    format!("{UNTAXED}{cap}{age}{year}{test}")
}

/// An age in years as a person says it, a half said in words.
fn age_name(age: f64) -> String {
    let whole = age.trunc();
    if (age - whole - HALF_A_YEAR).abs() < f64::EPSILON {
        format!("{whole} and a half")
    } else {
        age.to_string()
    }
}

/// A source of income as a state's table is read out.
const fn source_name(source: Source) -> &'static str {
    match source {
        Source::Wages => "Wages",
        Source::Pension => "Pensions",
        Source::Distribution => "Retirement withdrawals, not early",
        Source::WorkplaceDistribution => "Workplace plan withdrawals, not early",
        Source::EarlyDistribution => "Retirement withdrawals, early",
        Source::Conversion => "Roth conversions",
        Source::Other => "Other income",
        Source::SocialSecurity => "Social Security",
        Source::Gains => "Long-term gains",
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::params::{Inflation, TaxTables};

    use super::*;

    fn rows(code: &str, year: i16) -> Vec<Vec<String>> {
        let params = TaxTables::embedded().params_for(year, &Inflation::constant(0.0));
        let sections = state_sections(&params, FilingStatus::Single, Some(code), year);
        sections.into_iter().flat_map(|each| each.rows).collect()
    }

    fn said(rows: &[Vec<String>], label: &str) -> Option<String> {
        let found = rows.iter().find(|row| row[0] == label);
        found.map(|row| row[1].clone())
    }

    #[test]
    fn a_state_s_table_says_what_it_leaves_untaxed_and_from_what_age() {
        let pennsylvania = rows("pa", 2026);
        let early = source_name(Source::EarlyDistribution);
        let untaxed = |label| said(&pennsylvania, label);
        assert_eq!(untaxed("Pensions").as_deref(), Some("Untaxed"));
        assert_eq!(untaxed("Roth conversions").as_deref(), Some("Untaxed"));
        assert_eq!(
            untaxed(source_name(Source::Distribution)).as_deref(),
            Some("Untaxed from 59 and a half")
        );
        assert_eq!(untaxed(early), None);
        assert_eq!(untaxed(DEFERRALS).as_deref(), Some("Taxed when paid in"));
        let iowa = rows("ia", 2026);
        assert_eq!(said(&iowa, early).as_deref(), Some("Untaxed from 55"));
        let oregon = rows("or", 2026);
        assert_eq!(said(&oregon, "Pensions"), None);
        assert_eq!(said(&oregon, DEFERRALS), None);
    }

    #[test]
    fn a_state_s_table_says_what_it_adjusts_its_tax_by() {
        let oregon = rows("or", 2026);
        assert_eq!(said(&oregon, DEDUCTION_AT_65).as_deref(), Some("$1,200"));
        assert_eq!(said(&oregon, SUBTRACTION).as_deref(), Some("$8,750"));
        assert_eq!(
            said(&oregon, SUBTRACTION_BAND).as_deref(),
            Some("$125,000 to $145,000")
        );
        assert_eq!(said(&oregon, CREDIT).as_deref(), Some("$263"));
        assert_eq!(said(&oregon, CREDIT_UNTIL).as_deref(), Some("$100,000"));
        assert_eq!(said(&oregon, CREDIT_AT_65), None);
        assert_eq!(said(&oregon, DEDUCTION_UNTIL), None);
        let illinois = rows("il", 2026);
        assert_eq!(
            said(&illinois, DEDUCTION_UNTIL).as_deref(),
            Some("$250,000")
        );
        assert_eq!(said(&illinois, SUBTRACTION), None);
        let iowa = rows("ia", 2026);
        assert_eq!(said(&iowa, CREDIT).as_deref(), Some("$40"));
        assert_eq!(said(&iowa, CREDIT_UNTIL), None);
        assert_eq!(said(&iowa, CREDIT_AT_65).as_deref(), Some("$20"));
        assert_eq!(said(&iowa, DEDUCTION_AT_65), None);
    }

    /// The rows of a state holding `keys` alone.
    fn rows_of(keys: &str) -> Vec<Vec<String>> {
        let table = toml::from_str(keys).unwrap();
        income_rows(&table, FilingStatus::Single)
    }

    #[test]
    fn a_limited_exclusion_says_its_cap_its_age_and_the_income_it_is_lost_at() {
        let capped = rows_of(
            "[[exclusions]]\nsources = [\"pension\", \"social-security\"]\nfrom-age = 65\ncap = { single = 20000, married-joint = 1 }\nless-social-security = true\n\n[exclusions.phase-out.loss.band]\nsingle = { from = 50000, to = 62000 }\nmarried-joint = { from = 1, to = 1 }\n",
        );
        assert_eq!(
            said(&capped, "Pensions; Social Security").as_deref(),
            Some(
                "Untaxed up to $20,000 a person, less their Social Security from 65, lost over $50,000 to $62,000 of AGI"
            )
        );
        let row = "[[exclusions]]\nsources = [\"pension\"]\n";
        let said_with = |test: &str| said(&rows_of(&format!("{row}{test}")), "Pensions").unwrap();
        assert_eq!(said_with(""), "Untaxed");
        assert_eq!(
            said_with(
                "\n[exclusions.phase-out]\nincome = \"agi-less-social-security\"\n\n[exclusions.phase-out.loss.band]\nsingle = { from = 9000, to = 9000 }\nmarried-joint = { from = 1, to = 1 }\n"
            ),
            "Untaxed, none over $9,000 of AGI without Social Security"
        );
        assert_eq!(
            said_with(
                "\n[exclusions.phase-out.loss.steps]\nsingle = [{ over = 100000, kept = 0.5 }, { over = 125000, kept = 0.0 }]\nmarried-joint = []\n"
            ),
            "Untaxed, 50% over $100,000, 0% over $125,000 of AGI"
        );
    }

    #[test]
    fn a_state_s_table_says_what_it_does_to_gains_and_its_deduction() {
        let rows = rows_of(
            "gains-untaxed = 0.4\n\n[deduction]\nsingle = 8000\nmarried-joint = 0\n\n[deduction-at-least]\nsingle = 700\nmarried-joint = 0\n\n[deduction-phase-out.loss.band]\nsingle = { from = 20000, to = 130000 }\nmarried-joint = { from = 0, to = 0 }\n\n[brackets]\nsingle = [{ over = 26000, rate = 0.02, fixed = 300 }]\nmarried-joint = []\n\n[federal-tax-subtraction]\n",
        );
        let expected = [
            (GAINS_UNTAXED, "40%"),
            (DEDUCTION_AT_LEAST, "$700"),
            (DEDUCTION_PHASE_OUT, "lost over $20,000 to $130,000 of AGI"),
            ("Owed once taxable income passes $26,000", "$300"),
            (SUBTRACTION_WHOLE, "All of it"),
        ];
        for (label, amount) in expected {
            assert_eq!(said(&rows, label).as_deref(), Some(amount), "{label}");
        }
    }

    #[test]
    fn washington_s_excise_is_a_section_beside_its_lack_of_an_income_tax() {
        let params = TaxTables::embedded().params_for(2026, &Inflation::constant(0.0));
        let sections = state_sections(&params, FilingStatus::MarriedJoint, Some("wa"), 2026);
        let [_, brackets, excise] = sections.as_slice() else {
            panic!("{sections:?}");
        };
        assert_eq!(brackets.note.as_deref(), Some(NO_INCOME_TAX));
        assert_eq!(excise.title, "Washington excise on long-term gains");
        let expected = [
            ["Gains left untaxed", "$290,000"],
            ["Rate on taxed gains over $0", "7%"],
            ["Rate on taxed gains over $1,000,000", "9.9%"],
        ];
        assert_eq!(excise.rows, expected);
        let oregon = state_sections(&params, FilingStatus::Single, Some("or"), 2026);
        assert_eq!(oregon.len(), 2);
    }

    #[test]
    fn a_bracket_shows_the_rate_the_law_sets_for_the_year() {
        let rate_in = |year| rows("ms", year).last().unwrap()[1].clone();
        assert_eq!(rate_in(2026), "4%");
        assert_eq!(rate_in(2027), "3.75%");
        assert_eq!(rate_in(2031), "3%");
    }
}
