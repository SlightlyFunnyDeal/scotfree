//! When a plan's dated items land: each resolved year is the one the
//! projection itself acts in.

use super::common;

use crate::engine::project::{Projection, Timeline, YearRow};

use common::{head, plan_from, run};

const ITEMS: &str = r#"
[[accounts]]
id = "cash"
kind = "cash"
owner = "me"
balance = 0

[[accounts]]
id = "k"
kind = "401k"
owner = "me"
balance = 100000
allocation = [
  { from = { date = 2026-01-01 }, stocks = 1.0 },
  { from = { age = 60, owner = "me" }, bonds = 1.0 },
]

[market.stocks]
mean = 0.10

[market.bonds]
mean = 0.0

[[events]]
id = "retire"
trigger = { age = 62, owner = "me" }

[[income]]
id = "salary"
kind = "salary"
owner = "me"
amount = 100000

[[income]]
id = "pension"
kind = "pension"
owner = "me"
amount = 20000
start = { event = "retire", offset = 2 }

[[income]]
id = "ss"
kind = "social-security"
owner = "me"
start = { age = 67, owner = "me" }

[[contributions]]
id = "save"
to = "k"
amount = 10000
end = { event = "retire" }

[[residency]]
country = "us"
state = "or"

[[residency]]
country = "us"
state = "tx"
from = { date = 2030-01-01 }
"#;

fn first_year(projection: &Projection, is_so: impl Fn(&YearRow) -> bool) -> Option<i16> {
    projection
        .years
        .iter()
        .find(|row| is_so(row))
        .map(|row| row.year)
}

fn pays(row: &YearRow, income: &str) -> bool {
    row.income.get(income).is_some_and(|&paid| paid > 0)
}

#[test]
fn each_dated_item_lands_in_the_year_the_projection_acts_on_it() {
    let timeline = Timeline::new(&plan_from(&head(ITEMS)));
    let projection = run(&head(ITEMS));

    // An event at an age lands in the year the age is reached.
    assert_eq!(timeline.events["retire"], Some(2042));
    assert_eq!(
        first_year(&projection, |row| row.ages["me"] == 62),
        Some(2042)
    );

    // An income on an event starts the offset after it.
    let window = timeline.income["pension"];
    assert_eq!(
        (window.start, window.end, window.on),
        (Some(2044), None, None)
    );
    assert_eq!(window.first(), Some(2044));
    assert_eq!(
        first_year(&projection, |row| pays(row, "pension")),
        Some(2044)
    );

    // A Social Security claim at an age lands in the first year it pays.
    assert_eq!(timeline.income["ss"].first(), Some(2047));
    assert_eq!(first_year(&projection, |row| pays(row, "ss")), Some(2047));

    // A contribution ending on an event is last paid that year.
    let window = timeline.contributions["save"];
    assert_eq!((window.start, window.end), (None, Some(2042)));
    assert_eq!(
        first_year(&projection, |row| row.contributions_employee == 0),
        Some(2043)
    );

    // A residency move lands in the first year taxed there.
    assert_eq!(timeline.residency, [None, Some(2030)]);
    assert_eq!(
        first_year(&projection, |row| row.taxes.state == 0),
        Some(2030)
    );

    // A glide step at an age lands in the first year it is held.
    assert_eq!(timeline.glide_steps["k"], [Some(2026), Some(2040)]);
    assert!(!timeline.glide_steps.contains_key("cash"));
    assert_eq!(
        first_year(&projection, |row| !row.growth.contains_key("k")),
        Some(2040)
    );
}
