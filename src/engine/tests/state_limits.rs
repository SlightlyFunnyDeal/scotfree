//! What a state's table can hold what it leaves untaxed to: a cap, a share,
//! an income; and what it can do to gains and at a bracket's floor. Each over
//! a table made here.

use super::common;

use crate::engine::params::{Inflation, Source, StateParams};
use crate::engine::plan::{Dollars, FilingStatus};
use crate::engine::tax::{self, StateIncome};

use common::{TENTH, flat_tenth, in_year, person, tables_with};

/// What a state taking a tenth of everything takes of `income` under `keys`.
fn owed(keys: &str, income: &StateIncome) -> Dollars {
    let status = if income.people.len() == 2 {
        FilingStatus::MarriedJoint
    } else {
        FilingStatus::Single
    };
    tax::state_tax(&flat_tenth(keys), status, income)
}

/// What one person born in 1950 owes on `income` at a federal AGI of `agi`.
fn owed_at(keys: &str, agi: Dollars, income: &[(Source, Dollars)]) -> Dollars {
    let people = [person(1950, 6, income)];
    owed(
        keys,
        &StateIncome {
            agi,
            ..in_year(2026, &people)
        },
    )
}

const PENSION: Source = Source::Pension;
const DRAWN: Source = Source::Distribution;

const CAPPED: &str = r#"
[[exclusions]]
sources = ["pension", "distribution"]
cap = { single = 20000, married-joint = 15000 }
"#;

#[test]
fn a_cap_is_one_for_each_person_across_a_row_s_sources() {
    assert_eq!(owed_at(CAPPED, 0, &[(PENSION, 20_000)]), 0);
    assert_eq!(owed_at(CAPPED, 0, &[(PENSION, 20_010)]), 1);
    let both = [(PENSION, 12_000), (DRAWN, 18_000)];
    assert_eq!(owed_at(CAPPED, 0, &both), 1_000);
    // Each of a couple has their own, and leaves what they do not use.
    let couple = [
        person(1950, 6, &[(PENSION, 40_000)]),
        person(1950, 6, &[(PENSION, 5_000)]),
    ];
    assert_eq!(owed(CAPPED, &in_year(2026, &couple)), 2_500);
}

#[test]
fn a_pooled_cap_is_the_couple_s_whoever_holds_the_income() {
    let keys = format!("{CAPPED}pooled = true\nfrom-age = 65\n");
    let couple = |older, younger, born| {
        let people = [
            person(1950, 6, &[(PENSION, older)]),
            person(born, 6, &[(PENSION, younger)]),
        ];
        owed(&keys, &in_year(2026, &people))
    };
    assert_eq!(couple(30_000, 0, 1950), 0);
    assert_eq!(couple(40_000, 0, 1950), 1_000);
    assert_eq!(couple(0, 40_000, 1950), 1_000);
    assert_eq!(couple(25_000, 15_000, 1950), 1_000);
    // Born 1970: 56 in 2026, with no cap to bring and nothing to use one on.
    assert_eq!(couple(40_000, 0, 1970), 2_500);
    assert_eq!(couple(0, 40_000, 1970), 4_000);
}

#[test]
fn a_later_row_leaves_untaxed_more_of_what_an_earlier_one_left() {
    let keys = r#"
[[exclusions]]
sources = ["pension"]
from-age = 62
cap = { single = 35000, married-joint = 35000 }

[[exclusions]]
sources = ["pension"]
from-age = 65
cap = { single = 30000, married-joint = 30000 }
"#;
    let born = |year| {
        let people = [person(year, 6, &[(PENSION, 100_000)])];
        owed(keys, &in_year(2026, &people))
    };
    assert_eq!(born(1965), 10_000);
    assert_eq!(born(1964), 6_500);
    assert_eq!(born(1962), 6_500);
    assert_eq!(born(1961), 3_500);
    // No more than there is.
    assert_eq!(owed_at(keys, 0, &[(PENSION, 50_000)]), 0);
}

#[test]
fn a_cap_less_social_security_falls_by_the_whole_benefit_and_not_below_none() {
    let keys = format!("{CAPPED}less-social-security = true\n");
    let drawing = |benefit| {
        let mut retired = person(1950, 6, &[(PENSION, 30_000)]);
        retired.receive_benefit(benefit);
        owed(&keys, &in_year(2026, &[retired]))
    };
    assert_eq!(drawing(0), 1_000);
    assert_eq!(drawing(12_000), 2_200);
    assert_eq!(drawing(20_000), 3_000);
    assert_eq!(drawing(45_000), 3_000);
}

#[test]
fn a_share_is_taken_before_the_cap() {
    let half = "[[exclusions]]\nsources = [\"pension\"]\nshare = 0.5\n";
    assert_eq!(owed_at(half, 0, &[(PENSION, 30_000)]), 1_500);
    let capped = format!("{half}cap = {{ single = 10000, married-joint = 10000 }}\n");
    assert_eq!(owed_at(&capped, 0, &[(PENSION, 16_000)]), 800);
    assert_eq!(owed_at(&capped, 0, &[(PENSION, 30_000)]), 2_000);
}

#[test]
fn a_band_takes_an_exclusion_evenly_from_its_foot_to_its_top() {
    let keys = format!(
        "{CAPPED}\n[exclusions.phase-out.loss.band]\nsingle = {{ from = 50000, to = 60000 }}\nmarried-joint = {{ from = 0, to = 0 }}\n"
    );
    let at = |agi| owed_at(&keys, agi, &[(PENSION, 30_000)]);
    assert_eq!(at(50_000), 1_000);
    assert_eq!(at(52_500), 1_500);
    assert_eq!(at(55_000), 2_000);
    assert_eq!(at(60_000), 3_000);
    assert_eq!(at(90_000), 3_000);
}

const CLIFF: &str = "
[exclusions.phase-out.loss.band]
single = { from = 100000, to = 100000 }
married-joint = { from = 150000, to = 150000 }
";

#[test]
fn a_band_of_no_width_is_a_cliff_a_dollar_past_it() {
    let keys = format!("{CAPPED}{CLIFF}");
    let at = |agi| owed_at(&keys, agi, &[(PENSION, 30_000)]);
    assert_eq!(at(100_000), 1_000);
    assert_eq!(at(100_001), 3_000);
}

#[test]
fn an_income_test_may_leave_the_taxable_benefits_out_of_the_agi() {
    let tested = |keys: &str, benefits| {
        let people = [person(1950, 6, &[(PENSION, 30_000)])];
        let income = StateIncome {
            agi: 110_000,
            taxable_social_security: benefits,
            ..in_year(2026, &people)
        };
        owed(keys, &income)
    };
    let whole = format!("{CAPPED}{CLIFF}");
    let less = format!("{CAPPED}\n[exclusions.phase-out]\nless-social-security = true\n{CLIFF}");
    assert_eq!(tested(&whole, 10_000), 3_000);
    assert_eq!(tested(&less, 10_000), 1_000);
    assert_eq!(tested(&less, 9_999), 3_000);
}

#[test]
fn steps_keep_each_their_share_above_their_own_income() {
    let keys = r#"
[[exclusions]]
sources = ["pension"]

[exclusions.phase-out.loss.steps]
single = [{ over = 100000, kept = 0.5 }, { over = 125000, kept = 0.25 }, { over = 150000, kept = 0.0 }]
married-joint = []
"#;
    let at = |agi| owed_at(keys, agi, &[(PENSION, 40_000)]);
    let stepped = [
        (100_000, 0),
        (100_001, 2_000),
        (125_000, 2_000),
        (125_001, 3_000),
        (150_000, 3_000),
        (150_001, 4_000),
    ];
    for (agi, tax) in stepped {
        assert_eq!(at(agi), tax, "{agi}");
    }
    let couple = [person(1950, 6, &[(PENSION, 40_000)]), person(1950, 6, &[])];
    let income = StateIncome {
        agi: 900_000,
        ..in_year(2026, &couple)
    };
    assert_eq!(owed(keys, &income), 0, "a status with no step keeps it all");
}

/// A state taxing Social Security, but none of it from 65.
const BENEFITS: &str = "
taxes-social-security = true

[[exclusions]]
sources = [\"social-security\"]
from-age = 65
";

#[test]
fn the_taxable_benefits_are_each_person_s_by_what_they_received() {
    let couple = |older, younger| {
        let mut people = [person(1950, 6, &[]), person(1964, 6, &[])];
        people[0].receive_benefit(older);
        people[1].receive_benefit(younger);
        let income = StateIncome {
            taxable_social_security: 40_000,
            ..in_year(2026, &people)
        };
        owed(BENEFITS, &income)
    };
    // Born 1950 and 1964: the younger's part alone is taxed.
    assert_eq!(couple(30_000, 10_000), 1_000);
    assert_eq!(couple(10_000, 30_000), 3_000);
    assert_eq!(couple(40_000, 0), 0);
    assert_eq!(couple(0, 25_000), 4_000);
}

#[test]
fn benefits_a_state_does_not_tax_reach_no_row() {
    let keys = "[[exclusions]]\nsources = [\"social-security\", \"pension\"]\ncap = { single = 20000, married-joint = 20000 }\n";
    let people = [person(1950, 6, &[(PENSION, 30_000)])];
    let income = StateIncome {
        taxable_social_security: 15_000,
        ..in_year(2026, &people)
    };
    assert_eq!(owed(keys, &income), 1_000);
    let taxing = format!("taxes-social-security = true\n{keys}");
    assert_eq!(owed(&taxing, &income), 2_500);
}

const FALLING: &str = "
[deduction]
single = 12000
married-joint = 24000

[deduction-at-65]
single = 1000
married-joint = 1000

[deduction-at-least]
single = 3000
married-joint = 6000

[deduction-phase-out.loss.band]
single = { from = 100000, to = 200000 }
married-joint = { from = 200000, to = 300000 }
";

#[test]
fn a_deduction_falls_across_its_band_to_what_is_least_left() {
    let deducted = |agi| (50_000 - 10 * owed_at(FALLING, agi, &[(PENSION, 50_000)])) as Dollars;
    // 13,000 with the 1,000 from 65.
    assert_eq!(deducted(100_000), 13_000);
    assert_eq!(deducted(150_000), 8_000);
    assert_eq!(deducted(200_000), 3_000);
    assert_eq!(deducted(700_000), 3_000);
}

#[test]
fn what_65_adds_may_be_kept_out_of_the_phase_out() {
    let keys = format!("deduction-at-65-kept = true\n{FALLING}");
    let deducted = |agi| (50_000 - 10 * owed_at(&keys, agi, &[(PENSION, 50_000)])) as Dollars;
    assert_eq!(deducted(100_000), 13_000);
    assert_eq!(deducted(150_000), 8_500);
    assert_eq!(deducted(200_000), 4_000);
}

#[test]
fn a_credit_falls_across_its_band_to_nothing() {
    let keys = "[exemption-credit]\nper-person = 400\n\n[exemption-credit.phase-out.loss.band]\nsingle = { from = 100000, to = 140000 }\nmarried-joint = { from = 0, to = 0 }\n";
    let at = |agi| owed_at(keys, agi, &[(PENSION, 50_000)]);
    assert_eq!(at(100_000), 4_600);
    assert_eq!(at(110_000), 4_700);
    assert_eq!(at(140_000), 5_000);
}

/// What someone with `other` income and `gains` owes under `keys`.
fn owed_on_gains(state: &StateParams, other: Dollars, gains: Dollars) -> Dollars {
    let people = [person(1980, 6, &[(Source::Other, other)])];
    let income = StateIncome {
        gains,
        ..in_year(2026, &people)
    };
    tax::state_tax(state, FilingStatus::Single, &income)
}

#[test]
fn a_share_of_gains_is_left_untaxed_and_a_loss_is_not() {
    let state = flat_tenth("gains-untaxed = 0.4\n");
    assert_eq!(owed_on_gains(&state, 50_000, 10_000), 5_600);
    assert_eq!(owed_on_gains(&state, 50_000, -10_000), 4_000);
    let all = flat_tenth("gains-untaxed = 1.0\n");
    assert_eq!(owed_on_gains(&all, 50_000, 10_000), 5_000);
}

#[test]
fn gains_with_brackets_of_their_own_stack_on_the_rest() {
    let state = flat_tenth(
        "[deduction]\nsingle = 10000\nmarried-joint = 0\n\n[gains-brackets]\nsingle = [{ over = 0, rate = 0.03 }, { over = 50000, rate = 0.04 }]\nmarried-joint = []\n",
    );
    // 40,000 taxable, then 10,000 of gains at 3% and 20,000 at 4%.
    assert_eq!(owed_on_gains(&state, 50_000, 30_000), 4_000 + 300 + 800);
    assert_eq!(owed_on_gains(&state, 50_000, 0), 4_000);
    // The 6,000 of deduction the rest does not use comes off the gains.
    assert_eq!(owed_on_gains(&state, 4_000, 26_000), 600);
    assert_eq!(owed_on_gains(&state, 50_000, -10_000), 3_000);
}

#[test]
fn a_subtraction_with_no_cap_takes_all_the_federal_tax() {
    let people = [person(1980, 6, &[(Source::Wages, 200_000)])];
    let income = StateIncome {
        federal_tax: 37_000,
        agi: 200_000,
        ..in_year(2026, &people)
    };
    assert_eq!(owed("[federal-tax-subtraction]\n", &income), 16_300);
}

#[test]
fn a_fixed_amount_is_owed_a_dollar_past_its_bracket_s_floor() {
    let keys = TENTH.replace("over = 0, rate", "over = 26000, fixed = 300, rate");
    let state: StateParams = toml::from_str(&keys).unwrap();
    assert_eq!(owed_on_gains(&state, 26_000, 0), 0);
    assert_eq!(owed_on_gains(&state, 26_010, 0), 301);
    assert_eq!(owed_on_gains(&state, 36_000, 0), 1_300);
}

/// Every new key, each amount stated once.
fn every_key() -> String {
    format!(
        "gains-untaxed = 0.25\ndeduction-at-65-kept = true\ndeduction-later = [{{ from = 2040, single = 5000, married-joint = 6000, at-least = {{ single = 4000, married-joint = 6000 }} }}]\n{FALLING}\n[gains-brackets]\nsingle = [{{ over = 1000, rate = 0.03, later = [{{ from = 2028, rate = 0.02 }}] }}]\nmarried-joint = [{{ over = 1000, rate = 0.03, unindexed = true }}]\n{CAPPED}less-social-security = true\npooled = true\nfrom-year = 2027\n{CLIFF}\n[[exclusions]]\nsources = [\"workplace-distribution\"]\nshare = 0.5\n\n[exclusions.phase-out.loss.steps]\nsingle = [{{ over = 1000, kept = 0.5 }}]\nmarried-joint = [{{ over = 2000, kept = 0.5 }}]\n"
    )
}

/// The table `keys` make, as 2036 reads it at 2% inflation: 1.219 times.
fn in_2036(keys: &str) -> StateParams {
    let brackets = TENTH.replace("[brackets]", "[states.ca.brackets]");
    let keys = keys
        .replace("[[", "[[states.ca.")
        .replace("\n[", "\n[states.ca.");
    let keys = keys.replace("[states.ca.[states.ca.", "[[states.ca.");
    let tables = tables_with(&format!("[states.ca]\n{keys}\n{brackets}"));
    let params = tables.params_for(2036, &Inflation::constant(0.02));
    params.states["ca"].clone()
}

#[test]
fn what_limits_an_exclusion_is_indexed_unless_the_law_fixes_it() {
    let later = toml::to_string(&in_2036(&every_key())).unwrap();
    for grown in [
        "single = 24380", // the cap
        "from = 121899",  // the deduction's band
        "from = 182849",  // the cliff
        "over = 1219",
        "over = 2438",
        "single = 3657", // what is least left
        "single = 6095", // a deduction still to come
        "single = 4876", // and its floor
        "rate = 0.02",   // the rate set for 2028
    ] {
        assert!(later.contains(grown), "{grown}: {later}");
    }
    assert!(
        later.contains("over = 1000"),
        "a fixed gains bracket: {later}"
    );
    let fixed = every_key()
        .replace("less-social-security = true", "unindexed = true")
        .replace(
            "[exclusions.phase-out.loss.band]",
            "[exclusions.phase-out]\nunindexed = true\n\n[exclusions.phase-out.loss.band]",
        )
        .replace("gains-untaxed", "deduction-unindexed = true\ngains-untaxed");
    let later = toml::to_string(&in_2036(&fixed)).unwrap();
    for held in ["single = 20000", "from = 150000", "single = 3000"] {
        assert!(later.contains(held), "{held}: {later}");
    }
}

#[test]
fn what_65_adds_is_indexed_only_where_the_table_says_so() {
    let keys = "[deduction-at-65]\nsingle = 2000\nmarried-joint = 1600\n\n[exemption-credit]\nper-person = 10\nat-65 = 100\n";
    let later = in_2036(&format!("\n{keys}"));
    assert_eq!(later.deduction_at_65.single, 2_000);
    assert_eq!(later.exemption_credit.unwrap().at_65, 100);
    let later = in_2036(&format!(
        "deduction-at-65-indexed = true\n\n{keys}at-65-indexed = true\n"
    ));
    assert_eq!(later.deduction_at_65.single, 2_438);
    assert_eq!(later.exemption_credit.unwrap().at_65, 122);
}

#[test]
fn a_deduction_takes_the_amount_the_law_has_set_by_the_year() {
    let stepping = "[states.ca]\ndeduction-unindexed = true\ndeduction-later = [{ from = 2030, single = 3000, married-joint = 6000 }, { from = 2028, single = 9300, married-joint = 18600 }]\n\n[states.ca.deduction]\nsingle = 8750\nmarried-joint = 17500\n";
    let deduction = |table: &str, year| {
        let params = tables_with(table).params_for(year, &Inflation::constant(0.02));
        params.states["ca"].deduction
    };
    let single = |year| deduction(stepping, year).single;
    assert_eq!(
        [
            single(2026),
            single(2027),
            single(2028),
            single(2030),
            single(2050)
        ],
        [8_750, 8_750, 9_300, 3_000, 3_000]
    );
    assert_eq!(deduction(stepping, 2029).married_joint, 18_600);
    // Indexed, a step grows from the table's own year: 3,000 over ten at 2%.
    let indexed = stepping.replace("deduction-unindexed = true\n", "");
    assert_eq!(deduction(&indexed, 2036).single, 3_657);
}

#[test]
fn a_deduction_s_floor_changes_with_it_only_where_the_law_says() {
    let floor = |year, least| {
        let table = format!(
            "[states.ca]\ndeduction-unindexed = true\ndeduction-at-least = {{ single = 9000, married-joint = 18000 }}\ndeduction-later = [{{ from = 2030, single = 3000, married-joint = 6000{least} }}]\n"
        );
        let params = tables_with(&table).params_for(year, &Inflation::constant(0.0));
        params.states["ca"].deduction_at_least.single
    };
    let least = ", at-least = { single = 2000, married-joint = 4000 }";
    assert_eq!([floor(2029, least), floor(2030, least)], [9_000, 2_000]);
    assert_eq!(floor(2030, ""), 9_000);
}

#[test]
fn a_test_of_the_state_s_income_reads_what_its_exclusions_leave() {
    // At 150,000 half of the 10,000 deduction is gone; the row takes 20,000
    // of the income first, and half the gains are never the state's.
    let own = "[deduction-phase-out]\nstate-income = true\n\n[deduction-phase-out.loss.band]";
    let falling = FALLING.replace("[deduction-phase-out.loss.band]", own);
    let keys = format!("gains-untaxed = 0.5\n{falling}{CAPPED}");
    let deducted = |pension, gains| {
        let people = [person(1950, 6, &[(PENSION, pension)])];
        let income = StateIncome {
            gains,
            agi: 1_000_000,
            ..in_year(2026, &people)
        };
        pension - 20_000 + gains / 2 - 10 * owed(&keys, &income)
    };
    let whole = deducted(120_000, 0);
    assert_eq!(deducted(100_000, 40_000), whole);
    assert_eq!(
        whole - deducted(170_000, 0),
        (whole - deducted(220_000, 0)) / 2
    );
    assert_eq!(deducted(120_000, 100_000), deducted(170_000, 0));
}

#[test]
fn a_row_waits_for_its_first_year() {
    let keys = format!("{CAPPED}from-year = 2027\n");
    let people = [person(1950, 6, &[(PENSION, 30_000)])];
    assert_eq!(owed(&keys, &in_year(2026, &people)), 3_000);
    assert_eq!(owed(&keys, &in_year(2027, &people)), 1_000);
}

#[test]
fn gains_fill_a_cap_an_even_part_for_each_of_a_couple() {
    let row = "[[exclusions]]\nsources = [\"pension\", \"gains\"]\nfrom-age = 65\ncap = { single = 20000, married-joint = 20000 }\n";
    let owing = |keys: &str, people: &[_], gains| {
        let income = StateIncome {
            gains,
            ..in_year(2026, people)
        };
        owed(keys, &income)
    };
    let alone = [person(1950, 6, &[(PENSION, 5_000)])];
    assert_eq!(owing(row, &alone, 15_000), 0);
    assert_eq!(owing(row, &alone, 25_000), 1_000);
    // A share the state never taxes fills nothing.
    let half = format!("gains-untaxed = 0.5\n{row}");
    assert_eq!(owing(&half, &alone, 30_000), 0);
    // 30,000 each: both old enough leave 10,000 each, one alone 40,000.
    let couple = |born| [person(1950, 6, &[]), person(born, 6, &[])];
    assert_eq!(owing(row, &couple(1950), 60_000), 2_000);
    assert_eq!(owing(row, &couple(1970), 60_000), 4_000);
    // A loss stays whole, and gains with rates of their own keep them.
    assert_eq!(
        owing(row, &[person(1950, 6, &[(PENSION, 25_000)])], -3_000),
        200
    );
    let own = format!(
        "[gains-brackets]\nsingle = [{{ over = 0, rate = 0.5 }}]\nmarried-joint = []\n{row}"
    );
    assert_eq!(owing(&own, &alone, 25_000), 5_000);
}

#[test]
fn every_key_writes_back_and_none_is_written_that_is_not_stated() {
    let stated = flat_tenth(&every_key());
    let written = toml::to_string(&stated).unwrap();
    assert_eq!(toml::from_str::<StateParams>(&written).unwrap(), stated);
    let bare = toml::to_string(&flat_tenth("")).unwrap();
    for key in ["cap", "share", "phase-out", "least", "gains", "fixed"] {
        assert!(!bare.contains(key), "{key}: {bare}");
    }
    let row = "[[exclusions]]\nsources = [\"pension\"]\n";
    for refused in [
        format!("{row}\n[exclusions.phase-out]\nunindexed = true\n"),
        format!(
            "{row}\n[exclusions.phase-out.loss]\nsteps = {{ single = [], married-joint = [] }}\nband = {{ single = {{ from = 0, to = 0 }}, married-joint = {{ from = 0, to = 0 }} }}\n"
        ),
    ] {
        assert!(
            toml::from_str::<StateParams>(&refused).is_err(),
            "{refused}"
        );
    }
}
