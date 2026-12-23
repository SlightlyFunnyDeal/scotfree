//! The states that cap what they leave untaxed or share it with other
//! income, each against figures the state publishes or worked by hand from its
//! 2026 table.

use super::common;

use crate::engine::params::Source::{
    self, Conversion, Distribution, EarlyDistribution, Pension, Wages,
};
use crate::engine::plan::Dollars;
use crate::engine::tax::{PersonIncome, StateIncome};

use common::{ALONE, aged, in_year, params_2026, person, taken_by};

/// What `code` takes in 2026 of one person with nothing else.
fn alone(code: &str, age: i16, source: Source, amount: Dollars) -> Dollars {
    taken_by(code, 2026, &[aged(age, &[(source, amount)])], ALONE)
}

/// What `code` takes in 2026 of a couple of one age, each withdrawing theirs.
fn couple(code: &str, age: i16, amounts: [Dollars; 2]) -> Dollars {
    let people = amounts.map(|amount| aged(age, &[(Distribution, amount)]));
    taken_by(code, 2026, &people, ALONE)
}

#[test]
fn alabama_subtracts_all_federal_tax_and_tests_its_own_income() {
    let owed = |people: &[PersonIncome], federal_tax| {
        let income = StateIncome {
            federal_tax,
            agi: people.iter().map(PersonIncome::total).sum(),
            ..in_year(2026, people)
        };
        common::owed(&params_2026().states["al"], &income)
    };
    // The withholding booklet's example of 44,200, ten dollars on and without
    // its dependents: 34,380 taxable.
    let working = [aged(40, &[(Wages, 44_210)]), aged(40, &[(Wages, 0)])];
    assert_eq!(owed(&working, 1_830), 1_639);
    // 2,775 of the standard deduction is left at 30,000, all 3,000 at the
    // 24,000 an age of 65 leaves taxed.
    let drawing = |age| [aged(age, &[(Distribution, 30_000)])];
    assert_eq!(owed(&drawing(64), 1_420), 1_175);
    assert_eq!(owed(&drawing(65), 585), 906);
    assert_eq!(alone("al", 60, Pension, 40_000), 0);
}

#[test]
fn arkansas_leaves_6_000_untaxed_and_rejoins_its_higher_table() {
    // The withholding formula's own example, less one credit of 29.
    assert_eq!(alone("ar", 40, Wages, 25_524), 467);
    // 3.7% of 41,530 less 367.20, less the credit.
    assert_eq!(alone("ar", 60, Pension, 50_000), 1_140);
    // 150,000 taxable: 94 and 3.7% of all over 4,700, less the credit.
    assert_eq!(alone("ar", 40, Wages, 152_470), 5_441);
}

#[test]
fn arizona_leaves_a_quarter_of_gains_and_2_100_at_65() {
    let owed = |age| taken_by("az", 2026, &[aged(age, &[(Pension, 60_020)])], (20_000, 0));
    // 2.5% of 75,020 less 16,100, then less 2,100 more.
    assert_eq!([owed(64), owed(65)], [1_473, 1_421]);
}

#[test]
fn colorado_fills_one_cap_with_social_security_first() {
    let pension = |age, amount, benefits| {
        taken_by(
            "co",
            2026,
            &[aged(age, &[(Pension, amount)])],
            (0, benefits),
        )
    };
    // 4.4% of 43,900, of 20,000 less at 55, and of 4,000 less again at 65.
    assert_eq!(
        [54, 55, 65].map(|age| pension(age, 60_000, 0)),
        [1_932, 1_052, 876]
    );
    assert_eq!(pension(66, 40_000, 17_000), 744);
    // Under 65 all 22,000 of benefits is untaxed up to an AGI of 75,000.
    assert_eq!(pension(63, 48_000, 22_000), 1_404);
    assert_eq!(pension(63, 58_000, 22_000), 1_932);
}

#[test]
fn colorado_cuts_its_deduction_at_300_000_and_grades_its_rates_in_2027() {
    let earning = |amount| [aged(50, &[(Wages, amount)]), aged(50, &[(Wages, 0)])];
    assert_eq!(taken_by("co", 2026, &earning(299_999), ALONE), 11_783);
    assert_eq!(taken_by("co", 2026, &earning(300_000), ALONE), 13_112);
    // The Blue Book: 125,000 taxable owes 5,500 at one rate and 5,175 after.
    let single = [aged(40, &[(Wages, 141_100)])];
    assert_eq!(taken_by("co", 2026, &single, ALONE), 5_500);
    assert_eq!(taken_by("co", 2027, &single, ALONE), 5_175);
}

#[test]
fn delaware_leaves_12_500_untaxed_from_60_gains_with_it() {
    // 24,250 taxable: 962 less a credit of 110.
    assert_eq!(alone("de", 62, Pension, 40_000), 852);
    // 36,750 taxable at 59: 1,653.13 less one.
    assert_eq!(alone("de", 59, Pension, 40_000), 1_543);
    // 21,750 taxable: 832 less two.
    assert_eq!(alone("de", 66, Pension, 40_000), 612);
    // 29,250 taxable of 5,000 and 40,000 of gains: 1,236.88 less one.
    let selling = [aged(62, &[(Pension, 5_000)])];
    assert_eq!(taken_by("de", 2026, &selling, (40_000, 0)), 1_127);
}

#[test]
fn georgia_leaves_35_000_untaxed_at_62_and_65_000_at_65_gains_with_it() {
    // The Employer's Tax Guide's couple, without its dependent: 4.99% of
    // 18,000.
    let working = [aged(40, &[(Wages, 48_000)]), aged(40, &[(Wages, 0)])];
    assert_eq!(taken_by("ga", 2026, &working, ALONE), 898);
    let withdrawn = [(61, 61_000), (62, 60_000), (65, 60_000)];
    let taken = withdrawn.map(|(age, amount)| alone("ga", age, Distribution, amount));
    assert_eq!(taken, [2_295, 499, 0]);
    // Of wages, 5,000 from 62.
    assert_eq!(
        [61, 62].map(|age| alone("ga", age, Wages, 61_000)),
        [2_295, 2_046]
    );
    // 70,000, half of it untaxed: 4.99% of 20,000.
    let selling = [aged(62, &[(Pension, 30_000)])];
    assert_eq!(taken_by("ga", 2026, &selling, (40_000, 0)), 998);
    // 70,000 from 2027: 4.99% of 105,000 less it and 15,000.
    let later = [aged(66, &[(Pension, 105_000)])];
    assert_eq!(taken_by("ga", 2027, &later, ALONE), 998);
}

#[test]
fn kentucky_leaves_31_110_of_retirement_income_untaxed_at_any_age() {
    // The withholding formula's own example.
    assert_eq!(alone("ky", 40, Wages, 39_240), 1_256);
    assert_eq!(alone("ky", 64, Pension, 40_000), 194);
    assert_eq!(alone("ky", 65, Pension, 40_000), 154);
    assert_eq!(alone("ky", 60, Conversion, 31_000), 0);
    // 3.5% of 80,000 less two caps and 6,720, less two credits.
    assert_eq!(couple("ky", 66, [40_000, 40_000]), 307);
}

#[test]
fn louisiana_leaves_12_324_untaxed_for_each_person_of_65() {
    // 3% of 50,000 less 12,838, then less the 12,324.
    assert_eq!(alone("la", 64, Pension, 50_000), 1_115);
    assert_eq!(alone("la", 65, Pension, 50_000), 745);
    assert_eq!(couple("la", 65, [40_000, 30_000]), 590);
    let mixed = [
        aged(65, &[(Distribution, 40_000)]),
        aged(64, &[(Distribution, 30_000)]),
    ];
    assert_eq!(taken_by("la", 2026, &mixed, ALONE), 960);
}

#[test]
fn maryland_takes_social_security_off_its_cap_and_no_ira_under_it() {
    let retired = |age, source, amount| {
        let mut person = aged(age, &[(source, amount)]);
        person.receive_benefit(24_000);
        taken_by("md", 2026, &[person], (0, 20_400))
    };
    assert_eq!(retired(64, Pension, 60_000), 2_484);
    // 16,600 untaxed and 1,000 more deducted, less the credit of 1,000.
    assert_eq!(retired(65, Pension, 60_000), 648);
    assert_eq!(retired(65, Distribution, 60_020), 1_437);
}

#[test]
fn maryland_s_exemptions_step_down_and_what_65_adds_does_not() {
    let earned = [100_000, 100_001, 150_001].map(|amount| alone("md", 40, Wages, amount));
    assert_eq!(earned, [4_384, 4_460, 7_082]);
    // 4,400 deducted: 7,260 and 5.5% of 5,600.
    assert_eq!(alone("md", 66, Wages, 160_000), 7_568);
    let joint = |amount| [aged(40, &[(Wages, amount)]), aged(40, &[(Wages, 0)])];
    assert_eq!(taken_by("md", 2026, &joint(150_000), ALONE), 6_443);
    assert_eq!(taken_by("md", 2026, &joint(150_001), ALONE), 6_595);
}

#[test]
fn michigan_s_maximum_is_a_couple_s_together() {
    // Revenue Administrative Bulletin 2026-1's example I, with 2026's
    // exemption: 4.25% of 12,100.
    let working = [person(1955, 6, &[(Wages, 18_000), (Pension, 5_000)])];
    assert_eq!(taken_by("mi", 2026, &working, (0, 12_000)), 514);
    assert_eq!(alone("mi", 60, Distribution, 80_000), 276);
    let younger = [Pension, EarlyDistribution].map(|source| alone("mi", 58, source, 80_000));
    assert_eq!(younger, [3_149, 3_149]);
    assert_eq!(couple("mi", 66, [80_000, 80_000]), 552);
    assert_eq!(couple("mi", 66, [160_000, 0]), 552);
}

#[test]
fn missouri_taxes_no_gains_and_loses_its_exemption_to_income() {
    // The tax chart's example B: 12,000 taxable.
    assert_eq!(alone("mo", 40, Wages, 28_100), 383);
    let selling = [aged(40, &[(Wages, 28_100)])];
    assert_eq!(taken_by("mo", 2026, &selling, (50_000, 0)), 383);
    let retired = [24_000, 28_000, 40_000].map(|amount| alone("mo", 60, Pension, amount));
    assert_eq!(retired, [11, 239, 943]);
    let working = [aged(40, &[(Wages, 50_000)]), aged(40, &[(Wages, 50_000)])];
    assert_eq!(taken_by("mo", 2026, &working, ALONE), 2_825);
}

#[test]
fn north_dakota_leaves_two_fifths_of_gains_untaxed() {
    // Its schedule at the top floors, 250,400 single and 304,850 joint.
    assert_eq!(alone("nd", 60, Wages, 266_500), 3_916);
    assert_eq!(couple("nd", 60, [337_050, 0]), 4_330);
    let selling = [aged(60, &[(Distribution, 60_000)])];
    assert_eq!(taken_by("nd", 2026, &selling, (20_000, 0)), 123);
    assert_eq!(alone("nd", 60, Distribution, 80_000), 279);
    assert_eq!(couple("nd", 60, [110_000, 0]), 0);
}

#[test]
fn new_york_leaves_20_000_untaxed_from_59_and_a_half() {
    // 586 and 5.4% of 38,100; 5.3% over 572 in 2027.
    let early = [aged(57, &[(Pension, 60_000)])];
    assert_eq!(taken_by("ny", 2026, &early, ALONE), 2_643);
    assert_eq!(taken_by("ny", 2027, &early, ALONE), 2_591);
    let retired = [aged(66, &[(Pension, 60_000)])];
    assert_eq!(taken_by("ny", 2026, &retired, (0, 25_500)), 1_563);
    assert_eq!(couple("ny", 66, [40_000, 40_000]), 971);
}

#[test]
fn oklahoma_leaves_10_000_untaxed_for_each_person() {
    // 50,025 taxable: its tax table says 2,036 single and 1,822 joint.
    assert_eq!(alone("ok", 60, Pension, 67_375), 2_036);
    assert_eq!(couple("ok", 60, [74_725, 0]), 1_822);
    assert_eq!(couple("ok", 60, [42_362, 42_363]), 1_822);
    let both = [person(1966, 6, &[(Pension, 8_000), (Wages, 49_375)])];
    assert_eq!(taken_by("ok", 2026, &both, ALONE), 1_676);
}

#[test]
fn south_carolina_keeps_what_65_adds_as_its_deduction_goes() {
    let taken = [(60, 50_000), (65, 50_000), (65, 101_000)]
        .map(|(age, amount)| alone("sc", age, Distribution, amount));
    // 34,727, 22,727 and 86,000 taxable: the last has no deduction but the
    // 15,000 of 65.
    assert_eq!(taken, [843, 452, 3_515]);
    assert_eq!(couple("sc", 66, [45_000, 45_000]), 739);
    // The whole 15,000 under 40,000: 1.99% of 12,000.
    assert_eq!(alone("sc", 60, Distribution, 30_000), 239);
}

#[test]
fn wisconsin_slides_its_deduction_on_what_it_taxes() {
    // The whole deduction under 20,120: 3.5% of 5,340.
    assert_eq!(alone("wi", 64, Pension, 20_000), 187);
    // 528.85 and 4.4% of 35,016.
    assert_eq!(alone("wi", 64, Pension, 60_000), 2_070);
    // The deduction is read at 36,000: 22,996 taxable.
    assert_eq!(alone("wi", 67, Pension, 60_000), 876);
    // At 52,000 for a couple, whoever holds it: 28,801 taxable.
    assert_eq!(couple("wi", 67, [50_000, 50_000]), 1_086);
    assert_eq!(couple("wi", 67, [100_000, 0]), 1_086);
}

#[test]
fn west_virginia_leaves_8_000_untaxed_at_65_social_security_first() {
    assert_eq!(alone("wv", 60, Pension, 60_000), 1_866);
    assert_eq!(alone("wv", 66, Pension, 61_000), 1_571);
    // The benefits use the 8,000 up, or 500 of it.
    let retired = |pension, benefits| {
        taken_by(
            "wv",
            2026,
            &[aged(66, &[(Pension, pension)])],
            (0, benefits),
        )
    };
    assert_eq!(retired(40_000, 19_800), 1_043);
    assert_eq!(retired(20_000, 500), 225);
    // 10,000 taxable of 20,000 of gains.
    assert_eq!(
        taken_by("wv", 2026, &[aged(66, &[(Pension, 0)])], (20_000, 0)),
        211
    );
}
