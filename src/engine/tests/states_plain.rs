//! The states whose tax is a deduction, brackets and a credit, each against
//! figures the state publishes or worked by hand from its 2026 table.

use super::common;

use crate::engine::params::Source::{Distribution, Pension};
use crate::engine::plan::Dollars;
use crate::engine::tax::PersonIncome;

use common::{person, taken_by};

/// Someone drawing a pension of `amount`, turning `age` in 2026.
fn pensioner(age: i16, amount: Dollars) -> PersonIncome {
    person(2026 - age, 6, &[(Pension, amount)])
}

/// A couple of these `ages` in 2026, the first withdrawing `amount`.
fn couple(ages: [i16; 2], amount: Dollars) -> [PersonIncome; 2] {
    let drawing = person(2026 - ages[0], 6, &[(Distribution, amount)]);
    [drawing, person(2026 - ages[1], 6, &[])]
}

const ALONE: (Dollars, Dollars) = (0, 0);

/// Taxable Social Security of `amount` beside the rest, and no gains.
const fn drawing(amount: Dollars) -> (Dollars, Dollars) {
    (0, amount)
}

#[test]
fn california_credits_each_person_until_a_high_income_takes_it() {
    // The Franchise Tax Board's own example: 125,000 taxable, jointly, owes
    // 4,590.24 before the credits of 158.
    assert_eq!(
        taken_by("ca", 2026, &couple([60, 60], 136_800), ALONE),
        4_274
    );
    assert_eq!(
        taken_by("ca", 2026, &couple([66, 66], 136_800), ALONE),
        3_958
    );
    // 50,000 taxable, whatever Social Security pays: 1,485.08 less 158.
    let retired = [pensioner(60, 55_900)];
    assert_eq!(taken_by("ca", 2026, &retired, drawing(30_000)), 1_327);
    // 284,100 taxable owes 22,738.86, less 88 of the credit: 29,222 of the
    // 65,833 it is lost across are passed.
    let high = [pensioner(60, 290_000)];
    assert_eq!(taken_by("ca", 2026, &high, ALONE), 22_651);
    // 1,100,000 taxable: 115,485.07, and 1% of the last 100,000.
    let highest = [pensioner(60, 1_105_900)];
    assert_eq!(taken_by("ca", 2026, &highest, ALONE), 116_485);
}

#[test]
fn the_district_taxes_one_schedule_for_all_and_takes_the_federal_deduction_in_2030() {
    let owed = |age, amount| taken_by("dc", 2026, &[pensioner(age, amount)], ALONE);
    // 60,000 taxable: the statute's own line.
    assert_eq!(owed(60, 75_000), 3_500);
    // 2,050 more deducted: 2,200 and 6.5% of 17,950.
    assert_eq!(owed(66, 75_000), 3_367);
    let high = couple([66, 64], 331_650);
    assert_eq!(taken_by("dc", 2026, &high, ALONE), 24_275);
    let higher = couple([60, 60], 1_130_000);
    assert_eq!(taken_by("dc", 2026, &higher, ALONE), 102_275);
    // 16,100 deducted: 6.5% of 1,100 less.
    let later = [pensioner(50, 65_000)];
    assert_eq!(taken_by("dc", 2029, &later, ALONE), 2_850);
    assert_eq!(taken_by("dc", 2030, &later, ALONE), 2_779);
}

#[test]
fn idaho_taxes_one_rate_over_a_floor_and_adds_to_its_deduction_at_65() {
    // 5.3% of 43,900 less 4,938.
    assert_eq!(taken_by("id", 2026, &[pensioner(60, 60_000)], ALONE), 2_065);
    // 32,200 and 3,300 deducted: 5.3% of 64,500 less 9,876.
    let retired = couple([66, 66], 100_000);
    assert_eq!(taken_by("id", 2026, &retired, drawing(30_000)), 2_895);
}

#[test]
fn indiana_s_rate_falls_in_2027() {
    // 2.95% of 49,000.
    assert_eq!(taken_by("in", 2026, &[pensioner(60, 50_000)], ALONE), 1_446);
    // 3,000 exempt: 2.95% of 77,000. The younger is 65 in 2027: 2.9% of
    // 76,000.
    let retired = couple([66, 64], 80_000);
    assert_eq!(taken_by("in", 2026, &retired, drawing(20_000)), 2_272);
    assert_eq!(taken_by("in", 2027, &retired, drawing(20_000)), 2_204);
}

#[test]
fn kansas_taxes_two_rates_and_adds_to_its_deduction_at_65() {
    // 50,000 taxable: 1,196 and 5.58% of 27,000. The state's tax table says
    // 2,701 for the 50 dollars ending there.
    assert_eq!(taken_by("ks", 2026, &[pensioner(60, 62_765)], ALONE), 2_703);
    assert_eq!(taken_by("ks", 2026, &[pensioner(66, 62_765)], ALONE), 2_655);
    // 27,960 deducted: 2,392 and 5.58% of 30,000. Its table says 4,065.
    assert_eq!(
        taken_by("ks", 2026, &couple([66, 66], 103_960), ALONE),
        4_066
    );
}

#[test]
fn massachusetts_adds_four_points_over_one_figure() {
    // 5% of 50,000 less 4,400.
    assert_eq!(taken_by("ma", 2026, &[pensioner(60, 50_000)], ALONE), 2_280);
    let retired = couple([66, 64], 109_500);
    assert_eq!(taken_by("ma", 2026, &retired, drawing(20_000)), 5_000);
    // 5% of 1,200,000 and 4% of the 92,250 over 1,107,750.
    let high = [pensioner(60, 1_204_400)];
    assert_eq!(taken_by("ma", 2026, &high, ALONE), 63_690);
}

#[test]
fn north_carolina_s_rate_falls_in_three_steps() {
    // 3.99% of 50,000 less 12,750, at any age.
    assert_eq!(taken_by("nc", 2026, &[pensioner(60, 50_000)], ALONE), 1_486);
    let retired = [pensioner(70, 50_000)];
    assert_eq!(taken_by("nc", 2026, &retired, drawing(10_000)), 1_486);
    // 74,500 taxable.
    let taken = [2026, 2027, 2029, 2030, 2033]
        .map(|year| taken_by("nc", year, &couple([60, 60], 100_000), ALONE));
    assert_eq!(taken, [2_973, 2_600, 2_600, 2_414, 2_228]);
}

#[test]
fn nebraska_credits_each_person_and_cuts_its_top_rate_in_2027() {
    // 50,000 taxable: 1,974.13 by the published schedule, less 176.
    assert_eq!(taken_by("ne", 2026, &[pensioner(60, 58_850)], ALONE), 1_798);
    assert_eq!(taken_by("ne", 2026, &[pensioner(66, 58_850)], ALONE), 1_705);
    // 80,000 taxable: 3,038.26 less two credits; 3.99% over 49,530 after.
    let retired = couple([66, 66], 101_100);
    assert_eq!(taken_by("ne", 2026, &retired, drawing(20_000)), 2_686);
    assert_eq!(taken_by("ne", 2027, &retired, drawing(20_000)), 2_516);
}
