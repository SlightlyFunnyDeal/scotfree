//! The retirement search as every surface says it: who retires and the
//! target share a person holds the search to, each age tried, the rows the
//! ages are tabled in, and what is asked and said when one is taken into the
//! plan.

use crate::engine::market::{History, Progress, RunError, monte_carlo};
use crate::engine::optimize::{
    Measure, RetirementAge, RetirementSearch, ages_to_retire_at, default_retiree, retirement_ages,
};
use crate::engine::params::TaxTables;
use crate::engine::plan::Plan;
use crate::engine::project::{Projection, Summary, project};
use serde::Deserialize;

use super::markets::{GOOD_ZONE, share};
use super::{AGAINST_PLAN, CURRENT_PLAN, FIGURES, option_cells};
use crate::client::codec::from_table;
use crate::client::forms::offers::RefSource;
use crate::client::forms::{FieldSpec, ToolAnswers};
use crate::client::present::{self, MoneyForm};
use crate::client::table::rate;

/// What the options say before anything is searched.
pub const NOTHING_SEARCHED: &str =
    "The ages you could retire at are searched here as soon as the plan is valid.";

/// What the tool is for, in a line.
pub const ABOUT: &str = "Each age you could retire at, with everything the plan starts or stops at retirement moved with it, in the plan's own market and in random ones.";

/// What names an age's columns before [`AGAINST_PLAN`] and the
/// [`FIGURES`].
pub const OPTION_COLUMNS: [&str; 3] = ["Retire at", "Lasts", present::SUCCESS];

const LASTS: &str = "Yes";
const OWN_AGE: &str = "(plan)";

/// The target share where none is stated: the one that reads as
/// comfortable.
pub const DEFAULT_TARGET: f64 = GOOD_ZONE;

/// The tool's settings as its form holds them: who retires, blank taking
/// the engine's [`default_retiree`], and the target share.
#[derive(Deserialize)]
pub struct Answers {
    person: Option<String>,
    success: Option<f64>,
}

/// The Retirement Date form's fields.
pub const FIELDS: &[FieldSpec] = &[
    FieldSpec::refers("person", "Who retires", RefSource::Person)
        .blank("First with a salary")
        .help("The person whose retirement age is searched."),
    FieldSpec::share("success", "Target success")
        .defaults_to("90%")
        .help("The share of random markets the plan must last in."),
];

impl ToolAnswers for Answers {
    const SLOT: &'static str = "retirement";
}

/// Who retires and the target share `answers`, the form's table, hold over
/// `plan`: a person it does not name taken as the engine's
/// [`default_retiree`].
#[must_use]
pub fn answers_in(plan: &Plan, answers: toml::Table) -> (String, f64) {
    let held = from_table::<Answers>(answers).ok();
    let (person, success) = held.map_or((None, None), |held| (held.person, held.success));
    let named = person.filter(|id| plan.person(id).is_some());
    (
        named.unwrap_or_else(|| default_retiree(plan)),
        success.unwrap_or(DEFAULT_TARGET),
    )
}

/// How many steps a search of `person`'s retirement over `plan` counts: a
/// Monte Carlo search for each age, and one for the plan as it stands.
#[must_use]
pub fn total(plan: &Plan, person: &str) -> usize {
    let trials = usize::try_from(plan.market().trials()).unwrap_or_default();
    (ages_to_retire_at(plan, person).len() + 1) * trials
}

/// What a search found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Every age tried.
    pub search: RetirementSearch,
    /// The plan as it stands, in its own market.
    pub baseline: Projection,
    /// Whether the plan as it stands lasts in its own market.
    pub is_lasting: bool,
    /// The share of random markets the plan lasts in as it stands.
    pub success: f64,
    /// The target share.
    pub target: f64,
}

/// Searches each age `person` could retire at over `plan`, and runs the
/// plan as it stands through the same markets.
///
/// # Errors
///
/// [`RunError::Refused`] for a target share outside 0 to 1, and as
/// [`retirement_ages`] refuses or is cancelled.
pub fn search(
    plan: &Plan,
    tables: &TaxTables,
    history: &History,
    (person, target): (&str, f64),
    progress: &Progress,
) -> Result<Found, RunError> {
    Measure::Success(target).check()?;
    let search = retirement_ages(plan, tables, history, person, progress)?;
    let runs = monte_carlo(plan, tables, history, progress)?.runs;
    Ok(Found {
        search,
        baseline: project(plan, tables),
        is_lasting: runs.planned.is_success,
        success: runs.success_rate(),
        target,
    })
}

impl Found {
    /// The same ages held to `target`: no age depends on it, so nothing is
    /// searched again.
    ///
    /// # Errors
    ///
    /// [`RunError::Refused`] for a target share outside 0 to 1.
    pub fn retargeted(&self, target: f64) -> Result<Self, RunError> {
        Measure::Success(target).check()?;
        Ok(Self {
            target,
            ..self.clone()
        })
    }

    /// The youngest age lasting in the plan's own market.
    #[must_use]
    pub fn earliest_lasting(&self) -> Option<&RetirementAge> {
        self.search.earliest(Measure::Planned)
    }

    /// The youngest age lasting in the target share of random markets.
    #[must_use]
    pub fn earliest_at_target(&self) -> Option<&RetirementAge> {
        self.search.earliest(Measure::Success(self.target))
    }

    /// The place among [`Found::search`]'s ages a highlight starts on: the
    /// earliest at the target, else the earliest lasting, else the first.
    #[must_use]
    pub fn leading(&self) -> usize {
        let ages = &self.search.ages;
        let at_target = ages.iter().position(|it| it.success_rate >= self.target);
        let lasting = || ages.iter().position(|it| it.is_lasting);
        at_target.or_else(lasting).unwrap_or_default()
    }

    /// The earliest ages, in a line: `Earliest: 58 in its own market, 61 in
    /// 90% of markets`.
    #[must_use]
    pub fn headline(&self) -> String {
        let last = self.search.ages.last().map_or(0, |it| it.age);
        let in_share = format!("in {} of markets", rate(self.target));
        let own = "in its own market";
        match (self.earliest_lasting(), self.earliest_at_target()) {
            (Some(lasting), Some(sure)) => {
                format!("Earliest: {} {own}, {} {in_share}", lasting.age, sure.age)
            }
            (Some(lasting), None) => format!(
                "Earliest: {} {own}; no age through {last} lasts {in_share}",
                lasting.age
            ),
            (None, Some(sure)) => format!(
                "Earliest: {} {in_share}; no age through {last} lasts {own}",
                sure.age
            ),
            (None, None) => format!("No age through {last} lasts {own}"),
        }
    }

    /// Who retires with the person searched, where anyone does, in a line.
    #[must_use]
    pub fn note(&self, plan: &Plan) -> Option<String> {
        let others = &self.search.others;
        (!others.is_empty()).then(|| {
            let names: Vec<&str> = others.iter().map(|id| plan.person_name(id)).collect();
            let retire = if names.len() == 1 {
                "retires"
            } else {
                "retire"
            };
            format!(
                "{} {retire} with {}: their salaries end on the same event.",
                names.join(" and "),
                plan.person_name(&self.search.owner)
            )
        })
    }

    /// What the plan's own row is called: `Current (62)`, the age it
    /// retires them at.
    #[must_use]
    pub fn current_label(&self) -> String {
        self.search.current.map_or_else(
            || CURRENT_PLAN.to_owned(),
            |age| format!("{CURRENT_PLAN} ({age})"),
        )
    }

    /// The plan's own row past its name, in `form`: whether it lasts, its
    /// success, and its figures.
    #[must_use]
    pub fn plan_cells(&self, deflated: bool, form: MoneyForm) -> Vec<String> {
        let summary = self.baseline.summary(deflated);
        let leading = [lasts(self.is_lasting, &summary), share(self.success)];
        leading
            .into_iter()
            .chain(option_cells(&summary, None, form))
            .collect()
    }

    /// What an age's row is called: the age, marked where it is the plan's
    /// own.
    #[must_use]
    pub fn age_label(&self, tried: &RetirementAge) -> String {
        if self.search.current == Some(tried.age) {
            format!("{} {OWN_AGE}", tried.age)
        } else {
            tried.age.to_string()
        }
    }

    /// One age's row past its name, in `form`: whether it lasts, its
    /// success, what it ends with against the plan, and its figures.
    #[must_use]
    pub fn cells(&self, tried: &RetirementAge, deflated: bool, form: MoneyForm) -> Vec<String> {
        let summary = tried.projection.summary(deflated);
        let plan = self.baseline.summary(deflated);
        let leading = [lasts(tried.is_lasting, &summary), share(tried.success_rate)];
        leading
            .into_iter()
            .chain(option_cells(&summary, Some(&plan), form))
            .collect()
    }

    /// What is asked before retiring at `tried` is taken into `plan`.
    #[must_use]
    pub fn take_question(&self, tried: &RetirementAge, plan: &Plan) -> String {
        let name = plan.person_name(&self.search.owner);
        let summary = tried.projection.summary(true);
        format!(
            "Retire {name} at {}? In its own market: {}. Success in random markets: {}.",
            tried.age,
            lasts(tried.is_lasting, &summary).to_lowercase(),
            share(tried.success_rate)
        )
    }
}

/// Whether a plan whose `summary` this is lasts in its own market: `Yes`,
/// `Short from 2051`, or, where it ends with less than it must leave,
/// `Leaves too little`.
#[must_use]
pub fn lasts(is_lasting: bool, summary: &Summary) -> String {
    match summary.first_unfunded_year {
        Some(year) if !is_lasting => format!("Short from {year}"),
        _ if !is_lasting => "Leaves too little".to_owned(),
        _ => LASTS.to_owned(),
    }
}

/// What is said once retiring `name` at `age` is taken into the plan.
#[must_use]
pub fn taken(name: &str, age: u8) -> String {
    format!("{name} now retires at {age}")
}

/// The options' columns: the age, whether it lasts, its success, then what
/// it ends with against the plan and the figures.
#[must_use]
pub fn option_columns() -> Vec<&'static str> {
    let rest = std::iter::once(AGAINST_PLAN).chain(FIGURES);
    OPTION_COLUMNS.into_iter().chain(rest).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::client::setup::examples::named;
    use crate::engine::optimize::RetirementSearch;

    fn couple() -> Plan {
        let (_, _, text) = named("mid-career-couple.toml").expect("the example");
        let fewer = format!("{text}\n[market.monte_carlo]\ntrials = 4\n");
        Plan::from_toml_str(&fewer).unwrap()
    }

    /// The couple spending so much that the plan runs short.
    fn short() -> Projection {
        let (_, _, text) = named("mid-career-couple.toml").expect("the example");
        let living = "name = \"Living expenses\"\namount = ";
        let body = text.replace(&format!("{living}50000"), &format!("{living}500000"));
        project(&Plan::from_toml_str(&body).unwrap(), &TaxTables::embedded())
    }

    /// Each of `ages` Priya could retire at, whether it lasts in its own
    /// market and its success, over the couple's own projection: what a
    /// search could find, the plan's own age 62.
    pub(crate) fn found(ages: &[(u8, bool, f64)]) -> Found {
        let projection = project(&couple(), &TaxTables::embedded());
        let tried = |&(age, is_lasting, success_rate): &(u8, bool, f64)| RetirementAge {
            age,
            projection: if is_lasting {
                projection.clone()
            } else {
                short()
            },
            is_lasting,
            success_rate,
        };
        Found {
            search: RetirementSearch {
                event: "retire-priya".to_owned(),
                owner: "priya".to_owned(),
                others: Vec::new(),
                current: Some(62),
                ages: ages.iter().map(tried).collect(),
            },
            baseline: projection.clone(),
            is_lasting: true,
            success: 0.95,
            target: DEFAULT_TARGET,
        }
    }

    #[test]
    fn blank_answers_take_the_first_earner_at_the_comfortable_share() {
        let plan = couple();
        assert_eq!(
            answers_in(&plan, toml::Table::new()),
            ("priya".to_owned(), 0.9)
        );
        let mut named = toml::Table::new();
        named.insert("person".into(), "marcus".into());
        named.insert("success".into(), 0.75.into());
        assert_eq!(answers_in(&plan, named), ("marcus".to_owned(), 0.75));
        let mut unknown = toml::Table::new();
        unknown.insert("person".into(), "nobody".into());
        assert_eq!(answers_in(&plan, unknown).0, "priya");
        assert!(
            search(
                &plan,
                &TaxTables::embedded(),
                History::embedded(),
                ("priya", 1.5),
                &Progress::default(),
            )
            .is_err(),
            "a target that is no share"
        );
    }

    #[test]
    fn a_search_counts_each_age_and_the_plan_through_the_markets() {
        let plan = couple();
        let ages = ages_to_retire_at(&plan, "priya").len();
        assert_eq!(total(&plan, "priya"), (ages + 1) * 4);
        let progress = Progress::default();
        let found = search(
            &plan,
            &TaxTables::embedded(),
            History::embedded(),
            ("priya", DEFAULT_TARGET),
            &progress,
        )
        .unwrap();
        assert_eq!(progress.done(), total(&plan, "priya"));
        assert_eq!(found.search.current, Some(62));
    }

    #[test]
    fn a_new_target_reads_the_same_ages_again() {
        let found = found(&[(58, false, 0.4), (60, true, 0.85), (62, true, 0.95)]);
        assert_eq!(found.earliest_at_target().map(|it| it.age), Some(62));
        let retargeted = found.retargeted(0.8).expect("a share");
        assert_eq!(retargeted.search, found.search);
        assert_eq!(retargeted.earliest_at_target().map(|it| it.age), Some(60));
        assert!(found.retargeted(1.5).is_err());
    }

    #[test]
    fn each_row_says_the_age_whether_it_lasts_and_its_success() {
        let found = found(&[(55, false, 0.4), (62, true, 0.95)]);
        let width = option_columns().len() - 1;
        assert_eq!(found.plan_cells(true, MoneyForm::Full).len(), width);
        let own = &found.search.ages[1];
        assert_eq!(found.age_label(own), "62 (plan)");
        assert_eq!(found.cells(own, true, MoneyForm::Full).len(), width);
        let other = &found.search.ages[0];
        assert_eq!(found.age_label(other), "55");
        assert_eq!(found.current_label(), "Current (62)");
        let plan_row = found.plan_cells(true, MoneyForm::Full);
        assert_eq!(
            plan_row[2], "",
            "the plan's own row sets nothing against itself"
        );
    }

    #[test]
    fn the_headline_names_the_earliest_ages_and_the_highlight_starts_on_one() {
        let ages = [
            (55, false, 0.1),
            (60, true, 0.5),
            (62, true, 0.92),
            (63, true, 0.97),
        ];
        let found = found(&ages);
        assert_eq!(found.earliest_lasting().map(|it| it.age), Some(60));
        assert_eq!(found.earliest_at_target().map(|it| it.age), Some(62));
        assert_eq!(
            found.headline(),
            "Earliest: 60 in its own market, 62 in 90% of markets"
        );
        assert_eq!(found.search.ages[found.leading()].age, 62);
        let early = &found.search.ages[0];
        assert!(found.cells(early, true, MoneyForm::Full)[0].starts_with("Short from "));
        let roomy = super::tests::found(&[(55, true, 0.95), (62, true, 0.97)]);
        assert_eq!(roomy.leading(), 0, "every age lasts, so the first leads");
    }

    #[test]
    fn a_partner_retiring_on_the_same_event_is_said() {
        let plan = couple();
        let mut found = found(&[(62, true, 0.95)]);
        assert_eq!(found.note(&plan), None);
        found.search.others = vec!["marcus".to_owned()];
        assert_eq!(
            found.note(&plan).unwrap(),
            "Marcus retires with Priya: their salaries end on the same event."
        );
    }

    #[test]
    fn taking_an_age_is_asked_and_said_in_the_person_s_name() {
        let plan = couple();
        let found = found(&[(58, true, 0.95)]);
        let asked = found.take_question(&found.search.ages[0], &plan);
        assert!(asked.starts_with("Retire Priya at 58?"), "{asked}");
        assert_eq!(taken("Priya", 58), "Priya now retires at 58");
    }
}
