//! The states that test income before they leave any of it untaxed, on both
//! sides of each test, against figures the state publishes or worked by hand
//! from its 2026 table.

use super::common;

use crate::engine::params::Source::{Distribution, Other, Pension, Wages, WorkplaceDistribution};
use crate::engine::plan::Dollars;

use common::{ALONE, aged, taken_by};

/// What `code` takes in 2026 of one person earning `wages`.
fn earning(code: &str, wages: Dollars) -> Dollars {
    taken_by(code, 2026, &[aged(40, &[(Wages, wages)])], ALONE)
}

/// What `code` takes in `year` of a couple earning `wages`.
fn couple_earning(code: &str, year: i16, wages: Dollars) -> Dollars {
    let people = [aged(40, &[(Wages, wages)]), aged(40, &[])];
    taken_by(code, year, &people, ALONE)
}

#[test]
fn connecticut_s_brackets_take_in_its_exemption_and_credit() {
    // The law gives 284.75, 4,375 and 13,000.
    assert_eq!(
        [28_000, 90_000].map(|wages| earning("ct", wages)),
        [277, 4_385]
    );
    assert_eq!(couple_earning("ct", 2026, 250_000), 13_000);
}

#[test]
fn connecticut_taxes_more_of_an_ira_and_benefits_as_income_rises() {
    let owed = |drawn, gains| {
        let retired = [aged(68, &[(Distribution, drawn)])];
        taken_by("ct", 2026, &retired, (gains, 20_400))
    };
    // An AGI of 74,400 leaves the gains of 14,000 alone taxed; 76,400 adds
    // 6,000 of the IRA's and a quarter of the 24,000 received. The law gives
    // 284.75.
    assert_eq!([owed(40_000, 14_000), owed(40_000, 16_000)], [0, 277]);
    // At 105,400 all of the IRA: the law gives 4,430.
    assert_eq!(owed(60_000, 25_000), 4_446);
}

#[test]
fn hawaii_taxes_an_ira_and_no_pension_and_caps_its_rate_on_gains() {
    // Its tax table's rows, read at their middles, say 1,893, 3,453 and
    // 1,856.
    assert_eq!(
        [48_144, 69_144].map(|wages| earning("hi", wages)),
        [1_891, 3_451]
    );
    assert_eq!(couple_earning("hi", 2026, 68_288), 1_854);
    let retired = [aged(70, &[(Pension, 50_000), (Distribution, 49_288)])];
    assert_eq!(taken_by("hi", 2026, &retired, (0, 25_500)), 1_891);
    // 6,902.40 on 120,000, and 7.25% of the gains.
    let selling = [aged(50, &[(Wages, 138_288)]), aged(50, &[])];
    assert_eq!(taken_by("hi", 2026, &selling, (50_000, 0)), 10_527);
}

#[test]
fn hawaii_s_brackets_and_deduction_widen_as_enacted() {
    let single = |year, wages| taken_by("hi", year, &[aged(40, &[(Wages, wages)])], ALONE);
    // 400,000 jointly and 600,000 alone, by 2027's and 2029's schedules.
    assert_eq!(couple_earning("hi", 2027, 418_288), 27_104);
    assert_eq!(single(2027, 609_144), 57_365);
    assert_eq!(couple_earning("hi", 2029, 420_288), 25_311);
    assert_eq!(single(2029, 610_144), 56_468);
    assert_eq!(single(2031, 613_144), 56_468);
}

#[test]
fn maine_loses_its_deduction_on_what_its_pension_deduction_leaves() {
    assert_eq!(earning("me", 60_000), 2_372);
    assert_eq!(couple_earning("me", 2026, 150_000), 6_769);
    // 29,824 of the pension untaxed: the cap less the whole benefit.
    let mut retired = aged(70, &[(Pension, 60_000)]);
    retired.receive_benefit(20_000);
    assert_eq!(taken_by("me", 2026, &[retired], (0, 17_000)), 413);
    // A fifth of the cap lost, and the deduction read at 107,991.
    let high = [aged(60, &[(Pension, 147_850)])];
    assert_eq!(taken_by("me", 2026, &high, ALONE), 5_786);
    // 400 more deducted from 2027.
    let later = taken_by("me", 2027, &[aged(40, &[(Wages, 60_000)])], ALONE);
    assert_eq!(later, 2_372 - 27);
}

#[test]
fn minnesota_steps_social_security_into_its_tax() {
    // Its tax table's rows, read at their middles, say 1,768 and 2,697.
    assert_eq!(
        [48_310, 75_300].map(|wages| earning("mn", wages)),
        [1_766, 3_597]
    );
    assert_eq!(couple_earning("mn", 2026, 80_600), 2_694);
    let retired = |pension| {
        let people = [aged(70, &[(Pension, pension)]), aged(70, &[])];
        taken_by("mn", 2026, &people, (0, 25_500))
    };
    // An AGI of 110,500 taxes none of it, 120,500 three tenths.
    assert_eq!([retired(85_000), retired(95_000)], [2_775, 3_976]);
}

#[test]
fn minnesota_s_deduction_falls_to_a_fifth() {
    // 11,278 left, then 3,060.
    assert_eq!(
        [350_000, 500_000].map(|wages| earning("mn", wages)),
        [27_669, 43_254]
    );
}

#[test]
fn montana_taxes_gains_at_rates_of_their_own() {
    assert_eq!(earning("mt", 76_100), 2_939);
    let old = [aged(70, &[(Wages, 76_100)])];
    assert_eq!(taken_by("mt", 2026, &old, ALONE), 2_610);
    let retired = [aged(70, &[(Distribution, 100_000)]), aged(70, &[])];
    assert_eq!(taken_by("mt", 2026, &retired, (50_000, 34_000)), 6_235);
    // 2027's rates and floors.
    let later = |wages, gains| taken_by("mt", 2027, &[aged(40, &[(Wages, wages)])], (gains, 0));
    assert_eq!([later(96_100, 0), later(66_100, 20_000)], [3_865, 3_005]);
}

#[test]
fn new_jersey_taxes_nothing_to_its_threshold_and_all_of_it_past() {
    assert_eq!([10_000, 10_100].map(|wages| earning("nj", wages)), [0, 127]);
    // Its tax table's rows say 1,824 and 1,923.
    assert_eq!(earning("nj", 61_010), 1_823);
    assert_eq!(couple_earning("nj", 2026, 87_000), 1_921);
}

#[test]
fn new_jersey_s_exclusion_is_a_cap_then_a_share_then_nothing() {
    let alone = |age, pension, benefits| {
        taken_by(
            "nj",
            2026,
            &[aged(age, &[(Pension, pension)])],
            (0, benefits),
        )
    };
    assert_eq!([alone(66, 90_000, 0), alone(61, 90_000, 0)], [182, 3_543]);
    // 37.5% at 110,000, which leaves Social Security out.
    assert_eq!(alone(66, 110_000, 25_500), 2_195);
    // The state's own examples: 2,500 of a 10,000 pension at 127,000, for
    // the spouse of 64 alone, and none of 109,000 at 150,450.
    let older = aged(64, &[(Pension, 10_000)]);
    let younger = aged(61, &[(Pension, 8_000), (Wages, 109_000)]);
    assert_eq!(taken_by("nj", 2026, &[older, younger], ALONE), 3_993);
    let past = [
        aged(67, &[(Pension, 109_000)]),
        aged(67, &[(Wages, 41_450)]),
    ];
    assert_eq!(taken_by("nj", 2026, &past, ALONE), 5_316);
}

#[test]
fn new_jersey_s_exclusion_reaches_gains_from_62() {
    let selling = |age| taken_by("nj", 2026, &[aged(age, &[]), aged(age, &[])], (80_000, 0));
    // 252 and 1.75% to 50,000, then 2.45% to 70,000 and 3.5% of 8,000.
    assert_eq!([selling(63), selling(61)], [0, 1_575]);
}

#[test]
fn new_mexico_taxes_benefits_past_an_income_and_exempts_a_low_one() {
    // Its schedule at 210,000 and 315,000 taxable.
    assert_eq!(earning("nm", 226_100), 9_748);
    assert_eq!(couple_earning("nm", 2026, 347_200), 14_624);
    // The low-income exemption whole at 20,000: 1.5% of 1,400.
    assert_eq!(earning("nm", 20_000), 21);
    let pair = |age| {
        let each = || aged(age, &[(Pension, 22_000)]);
        taken_by("nm", 2026, &[each(), each()], ALONE)
    };
    assert_eq!([pair(66), pair(64)], [54, 171]);
    let retired = |drawn| {
        taken_by(
            "nm",
            2026,
            &[aged(70, &[(Distribution, drawn)])],
            (0, 30_000),
        )
    };
    assert_eq!([retired(70_000), retired(70_001)], [2_124, 3_569]);
}

#[test]
fn ohio_owes_a_fixed_amount_past_its_floor() {
    // The booklet's example: 68,050 taxable.
    assert_eq!(earning("oh", 70_200), 1_487);
    assert_eq!([28_450, 28_451].map(|wages| earning("oh", wages)), [0, 332]);
    // The credit for 65 goes a dollar past 101,899.
    let retired = |age, pension| taken_by("oh", 2026, &[aged(age, &[(Pension, pension)])], ALONE);
    assert_eq!(
        [
            retired(66, 101_899),
            retired(66, 101_900),
            retired(64, 101_899)
        ],
        [2_316, 2_366, 2_366]
    );
    let couple = [aged(67, &[(Distribution, 75_000)]), aged(60, &[])];
    assert_eq!(taken_by("oh", 2026, &couple, (0, 30_000)), 1_510);
}

#[test]
fn rhode_island_exempts_a_workplace_plan_and_no_ira_to_an_income() {
    let retired = |age, ira| {
        let income = [(WorkplaceDistribution, 40_000), (Distribution, ira)];
        taken_by("ri", 2026, &[aged(age, &income)], (0, 25_000))
    };
    assert_eq!([retired(68, 20_000), retired(66, 20_000)], [133, 2_571]);
    assert_eq!([retired(68, 45_500), retired(68, 45_501)], [1_089, 3_647]);
    // Its schedule at 186,450 taxable, and three fifths of the deduction
    // kept at 270,000.
    assert_eq!(
        [202_900, 270_000].map(|wages| earning("ri", wages)),
        [8_036, 12_449]
    );
    // The benefits' age goes in 2027: 3.75% of 10,000 less.
    let claimed = |year| {
        taken_by(
            "ri",
            year,
            &[aged(63, &[(Distribution, 30_000)])],
            (0, 10_000),
        )
    };
    assert_eq!([claimed(2026), claimed(2027)], [883, 508]);
}

#[test]
fn utah_loses_its_credit_and_social_security_s_to_income() {
    // Past 18,696 the credit of 966 falls: 923 of it is left at 22,000.
    assert_eq!(
        [18_696, 22_000, 60_000].map(|wages| earning("ut", wages)),
        [0, 56, 2_241]
    );
    let retired = |drawn| {
        taken_by(
            "ut",
            2026,
            &[aged(68, &[(Distribution, drawn)])],
            (0, 21_124),
        )
    };
    assert_eq!([retired(32_876), retired(40_000)], [956, 1_544]);
    let couple = [aged(68, &[(Distribution, 60_000)]), aged(68, &[])];
    assert_eq!(taken_by("ut", 2026, &couple, (0, 32_722)), 1_525);
}

#[test]
fn vermont_taxes_benefits_across_a_band_and_not_the_first_gains() {
    // Its schedule's 1,700.13 at 50,750, and 6.6% of 36,000.
    assert_eq!(earning("vt", 100_000), 4_076);
    let retired = [35_000, 40_000, 45_000].map(|drawn| {
        taken_by(
            "vt",
            2026,
            &[aged(70, &[(Distribution, drawn)])],
            (0, 20_000),
        )
    });
    assert_eq!(retired, [685, 1_188, 1_690]);
    let couple = [aged(70, &[(Distribution, 55_000)]), aged(64, &[])];
    assert_eq!(taken_by("vt", 2026, &couple, (0, 20_000)), 1_246);
    // 5,000 of the gains, for one person or two: 41,750 and 28,500 taxable.
    let one = [aged(40, &[(Other, 50_000)])];
    assert_eq!(taken_by("vt", 2026, &one, (10_000, 0)), 1_399);
    let two = [aged(40, &[(Other, 50_000)]), aged(40, &[])];
    assert_eq!(taken_by("vt", 2026, &two, (10_000, 0)), 955);
}

#[test]
fn virginia_s_age_deduction_goes_with_income_and_its_standard_one_in_2030() {
    let retired = |age, pension, benefits| {
        taken_by(
            "va",
            2026,
            &[aged(age, &[(Pension, pension)])],
            (0, benefits),
        )
    };
    assert_eq!(retired(64, 60_000, 0), 2_636);
    // All 12,000 at 50,000, 2,000 left at 60,000, and none at 62,000.
    assert_eq!(retired(65, 50_000, 0), 1_325);
    assert_eq!(retired(65, 60_000, 17_000), 2_475);
    assert_eq!(retired(65, 62_000, 0), 2_705);
    let each = || aged(66, &[(Pension, 43_500)]);
    assert_eq!(taken_by("va", 2026, &[each(), each()], ALONE), 2_850);
    let later = |year| taken_by("va", year, &[aged(40, &[(Wages, 60_010)])], ALONE);
    assert_eq!([later(2027), later(2030)], [2_611, 2_967]);
}
