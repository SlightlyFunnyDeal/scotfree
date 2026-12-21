use crate::engine::market::Progress;
use crate::engine::params::TaxTables;
use crate::engine::plan::{FilingStatus, Item, Plan, PlanDate, Trigger};
use crate::engine::project::{project, validate_plan};

use toml::Table;

use super::{LifeStage, SetupAnswers, generate};

use crate::client::codec::from_table;

const START_YEAR: i16 = 2026;

/// A filled-in answer to every question, so a generated plan is the
/// richest shape the form can build.
const ANSWERED: &str = r#"
name = "Jordan Example"
birth = 1975
retirement_age = 62
salary = 150000
social_security = 40000
benefit_from = "figure"
claim_age = 67
partner_name = "Alex"
partner_birth = 1979
partner_retirement_age = 65
partner_salary = 90000
partner_social_security = 30000
partner_benefit_from = "figure"
partner_claim_age = 67
state = "or"
has_workplace = true
has_ira = true
has_roth = true
has_hsa = true
has_brokerage = true
has_cash = true
workplace = 250000
partner_workplace = 90000
workplace_saving = 0.08
partner_workplace_saving = 0.05
has_match = true
partner_has_match = true
partner_employer_match = 1.0
partner_employer_match_up_to = 0.04
ira = 40000
roth = 30000
partner_roth = 15000
hsa = 12000
brokerage = 60000
cash = 25000
has_pension = true
pension_amount = 20000
pension_age = 60
spending = 90000
"#;

fn answered(filing: FilingStatus, stage: LifeStage, body: &str) -> SetupAnswers {
    from_table(as_table(filing, stage, body)).expect("the answers parse")
}

fn generated(filing: FilingStatus, stage: LifeStage, body: &str) -> Plan {
    let tables = TaxTables::embedded();
    generate::plan(&answered(filing, stage, body), START_YEAR, &tables)
        .expect("the answers build a plan")
}

fn benefit_of<'a>(plan: &'a Plan, owner: &str) -> &'a crate::engine::plan::Income {
    plan.income
        .iter()
        .find(|income| income.id == format!("ss-{owner}"))
        .expect("the benefit")
}

fn every_household() -> impl Iterator<Item = (FilingStatus, LifeStage)> {
    FilingStatus::ALL.iter().copied().flat_map(|filing| {
        LifeStage::ALL
            .iter()
            .copied()
            .map(move |stage| (filing, stage))
    })
}

/// The answers a form holding `body` under this filing and stage would
/// have been applied with.
fn as_table(filing: FilingStatus, stage: LifeStage, body: &str) -> Table {
    format!(
        "filing = \"{}\"\nstage = \"{}\"\n{body}",
        filing.as_str(),
        stage.as_str()
    )
    .parse()
    .expect("the answers are a table")
}

#[test]
fn every_household_the_form_asks_about_validates_and_projects() {
    let tables = TaxTables::embedded();
    for (filing, stage) in every_household() {
        for body in ["", ANSWERED] {
            let plan = generated(filing, stage, body);
            let issues = validate_plan(&plan, &tables);
            assert!(issues.is_empty(), "{filing:?} {stage:?}: {issues:?}");
            let projection = project(&plan, &tables);
            assert!(!projection.years.is_empty(), "{filing:?} {stage:?}");
            let invested = plan.accounts.iter().filter(|account| account.id != "cash");
            assert!(
                invested.clone().all(|account| account.allocation.is_some()),
                "a new invested account holds a mix: {filing:?} {stage:?}"
            );
        }
    }
}

#[test]
fn the_people_a_filing_status_names_are_the_ones_it_needs() {
    for stage in LifeStage::ALL.iter().copied() {
        let single = generated(FilingStatus::Single, stage, ANSWERED);
        assert_eq!(single.household.people.len(), 1, "{stage:?}");
        let joint = generated(FilingStatus::MarriedJoint, stage, ANSWERED);
        assert_eq!(joint.household.people.len(), 2, "{stage:?}");
    }
}

#[test]
fn nothing_a_generated_plan_names_dangles() {
    for (filing, stage) in every_household() {
        let plan = generated(filing, stage, ANSWERED);
        let people: Vec<&str> = plan
            .household
            .people
            .iter()
            .map(|person| person.id.as_str())
            .collect();
        let events: Vec<&str> = plan.events.iter().map(|event| event.id.as_str()).collect();
        let named = format!("{filing:?} {stage:?}");
        let resolves = |trigger: Option<&Trigger>| {
            let Some(trigger) = trigger else {
                return true;
            };
            trigger
                .owner
                .as_ref()
                .is_none_or(|owner| people.contains(&owner.as_str()))
                && trigger
                    .event
                    .as_ref()
                    .is_none_or(|event| events.contains(&event.as_str()))
        };
        for account in &plan.accounts {
            assert!(people.contains(&account.owner.as_str()), "{named}");
        }
        for income in &plan.income {
            assert!(people.contains(&income.owner.as_str()), "{named}");
            assert!(resolves(income.start.as_ref()), "{named}: {income:?}");
            assert!(resolves(income.end.as_ref()), "{named}: {income:?}");
        }
        for event in &plan.events {
            assert!(resolves(Some(&event.trigger)), "{named}: {event:?}");
        }
    }
}

#[test]
fn a_salary_stops_where_the_person_retires_and_a_retiree_has_none() {
    let working = generated(FilingStatus::Single, LifeStage::Working, ANSWERED);
    assert_eq!(working.events.len(), 1, "a retirement to end the salary at");
    let salary = working
        .income
        .iter()
        .find(|income| income.id == "salary-jordanexample-1")
        .expect("the salary");
    assert!(salary.end.is_some(), "it ends at the retirement");

    let retired = generated(FilingStatus::Single, LifeStage::Retired, ANSWERED);
    assert!(retired.events.is_empty(), "nothing left to retire at");
    assert!(
        retired
            .income
            .iter()
            .all(|income| income.kind.as_str() != "salary"),
        "a retiree earns none"
    );
    let benefit = retired.income.first().expect("the benefit");
    let claimed = benefit.start.as_ref().expect("a benefit states its claim");
    assert_eq!(
        claimed.age,
        Some(67),
        "a retiree short of the claim age claims at it"
    );

    let older = ANSWERED.replace("birth = 1975", "birth = 1955");
    let retired = generated(FilingStatus::Single, LifeStage::Retired, &older);
    let benefit = retired.income.first().expect("the benefit");
    let claimed = benefit.start.as_ref().expect("a benefit states its claim");
    assert_eq!(
        claimed.date.map(PlanDate::year),
        Some(START_YEAR),
        "a retiree past it claims from the plan's first year"
    );
}

#[test]
fn a_working_person_with_no_figure_typed_gets_a_benefit_computed_from_a_career() {
    let tables = TaxTables::embedded();
    let untyped = ANSWERED.replace("social_security = 40000\n", "");
    let plan = generated(FilingStatus::MarriedJoint, LifeStage::Working, &untyped);
    let computed = benefit_of(&plan, "jordanexample-1");
    assert_eq!(computed.amount, None, "left for the engine");
    assert!(computed.is_derived());
    assert_eq!(
        computed.start.as_ref().and_then(|start| start.age),
        Some(67)
    );
    let record = &plan.household.people[0].earnings;
    assert_eq!(record.keys().next(), Some(&(1975 + 22)), "from age 22");
    assert_eq!(record.keys().next_back(), Some(&(START_YEAR - 1)));
    let params = crate::engine::project::benefit_params(&plan, &tables).expect("a formula");
    let ratio = params
        .wage_ratio(START_YEAR - 1, START_YEAR)
        .expect("an index");
    assert_eq!(
        record[&(START_YEAR - 1)],
        (150_000.0 * ratio).round() as i64,
        "the salary a year back by the wage growth"
    );
    assert!(
        record[&2000] < record[&2024],
        "scaled down by the wage index"
    );

    let typed = benefit_of(&plan, "alex-1");
    assert_eq!(typed.amount, Some(30_000), "the partner's figure stands");
    assert!(plan.household.people[1].earnings.is_empty());

    assert_eq!(validate_plan(&plan, &tables), []);
    let found =
        crate::engine::optimize::optimize_claims(&plan, &tables, &[], &[], &Progress::default())
            .unwrap();
    assert_eq!(
        found.incomes,
        ["ss-jordanexample-1"],
        "and the claim search takes it"
    );
    assert_eq!(found.candidates.len(), 9);
}

#[test]
fn a_retiree_s_benefit_is_computed_from_what_they_last_earned() {
    let tables = TaxTables::embedded();
    let untyped = ANSWERED.replace("social_security = 40000\n", "");
    let stopped = untyped.replace(
        "retirement_age = 62",
        "retirement_age = 45\nworking_since = 1998",
    );
    let retired = generated(FilingStatus::Single, LifeStage::Retired, &stopped);
    let computed = benefit_of(&retired, "jordanexample-1");
    assert_eq!(computed.amount, None, "a retiree's is computed too");
    let record = &retired.household.people[0].earnings;
    assert_eq!(record.keys().next(), Some(&1998), "from when they started");
    assert_eq!(
        record.keys().next_back(),
        Some(&(1975 + 45 - 1)),
        "to the year before they stopped"
    );
    assert_eq!(validate_plan(&retired, &tables), []);

    let unpaid = stopped.replace("salary = 150000\n", "");
    let retired = generated(FilingStatus::Single, LifeStage::Retired, &unpaid);
    assert!(
        retired
            .income
            .iter()
            .all(|income| !income.id.starts_with("ss-")),
        "no salary, so nothing to compute a benefit from"
    );
}

#[test]
fn a_name_that_writes_nothing_down_still_gets_an_id_of_its_own() {
    let plan = generated(
        FilingStatus::MarriedJoint,
        LifeStage::Working,
        "name = \"!!!\"\npartner_name = \"???\"\n",
    );
    let ids: Vec<&str> = plan
        .household
        .people
        .iter()
        .map(|person| person.id.as_str())
        .collect();
    assert_eq!(ids, ["person-1", "person-2"], "{ids:?}");
}

#[test]
fn two_people_spelt_the_same_are_still_two_people() {
    let plan = generated(
        FilingStatus::MarriedJoint,
        LifeStage::Working,
        "name = \"Sam Lee\"\npartner_name = \"sam-lee\"\n",
    );
    let ids: Vec<&str> = plan
        .household
        .people
        .iter()
        .map(|person| person.id.as_str())
        .collect();
    assert_eq!(ids, ["samlee-1", "samlee-2"], "{ids:?}");
    let issues = validate_plan(&plan, &TaxTables::embedded());
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn a_typed_name_is_kept_as_the_person_s_name_beside_the_id_made_of_it() {
    let plan = generated(FilingStatus::MarriedJoint, LifeStage::Working, ANSWERED);
    let partner = &plan.household.people[1];
    assert_eq!(partner.name.as_deref(), Some("Alex"));
    assert_eq!(partner.display_name(), "Alex");
    assert_eq!(partner.id, "alex-1");
}

#[test]
fn a_birth_year_is_taken_as_mid_year_and_a_date_as_given() {
    let births = |body: &str| {
        let plan = generated(FilingStatus::MarriedJoint, LifeStage::Working, body);
        plan.household
            .people
            .iter()
            .map(|person| person.birth)
            .collect::<Vec<_>>()
    };
    let on = |year, month, day| PlanDate(jiff::civil::date(year, month, day));
    assert_eq!(births(ANSWERED), [on(1975, 7, 2), on(1979, 7, 2)]);
    let dated = ANSWERED.replace("birth = 1975", "birth = 1975-01-01");
    assert_eq!(births(&dated), [on(1975, 1, 1), on(1979, 7, 2)]);
}

fn balances(plan: &Plan) -> Vec<(&str, i64, bool)> {
    let held = plan.accounts.iter();
    held.map(|account| (account.id.as_str(), account.balance, account.roth))
        .collect()
}

#[test]
fn each_kind_picked_is_an_account_holding_its_balance() {
    let single = generated(FilingStatus::Single, LifeStage::Working, ANSWERED);
    assert_eq!(
        balances(&single),
        [
            ("cash", 25_000, false),
            ("jordanexample-1-401k", 250_000, false),
            ("jordanexample-1-ira", 40_000, false),
            ("jordanexample-1-roth", 30_000, true),
            ("hsa", 12_000, false),
            ("brokerage", 60_000, false),
        ]
    );
    let joint = generated(FilingStatus::MarriedJoint, LifeStage::Working, ANSWERED);
    let ids: Vec<&str> = joint
        .accounts
        .iter()
        .map(|account| account.id.as_str())
        .collect();
    assert!(
        ids.contains(&"alex-1-401k") && ids.contains(&"alex-1-roth"),
        "{ids:?}"
    );
    assert!(
        !ids.contains(&"alex-1-ira"),
        "a partner with nothing in a kind holds none"
    );
    let saving_only = ANSWERED.replace("partner_workplace = 90000\n", "");
    let joint = generated(FilingStatus::MarriedJoint, LifeStage::Working, &saving_only);
    let partner_401k = joint
        .accounts
        .iter()
        .find(|account| account.id == "alex-1-401k");
    assert_eq!(
        partner_401k.map(|account| account.balance),
        Some(0),
        "saving into it opens it"
    );
}

#[test]
fn a_household_that_picks_no_kind_has_the_cash_account_alone() {
    let plan = generated(
        FilingStatus::MarriedJoint,
        LifeStage::Working,
        "salary = 80000",
    );
    assert_eq!(balances(&plan), [("cash", 0, false)]);
    assert_eq!(plan.contributions, []);
}

#[test]
fn saving_and_its_match_are_shares_of_the_salary_ending_with_it() {
    let joint = generated(FilingStatus::MarriedJoint, LifeStage::Working, ANSWERED);
    let said: Vec<(&str, Option<f64>, Option<(f64, f64)>, Option<&str>)> = (joint.contributions)
        .iter()
        .map(|paid| {
            let matched = paid.matching.map(|matched| (matched.rate, matched.up_to));
            (paid.id.as_str(), paid.rate, matched, paid.of.as_deref())
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                "jordanexample-1-401k-saving",
                Some(0.08),
                None,
                Some("salary-jordanexample-1")
            ),
            (
                "jordanexample-1-401k-match",
                None,
                Some((0.5, 0.06)),
                Some("salary-jordanexample-1")
            ),
            (
                "alex-1-401k-saving",
                Some(0.05),
                None,
                Some("salary-alex-1")
            ),
            (
                "alex-1-401k-match",
                None,
                Some((1.0, 0.04)),
                Some("salary-alex-1")
            ),
        ]
    );
    let ends = joint.contributions.iter().map(|paid| paid.end.as_ref());
    assert!(
        ends.into_iter()
            .all(|end| end.and_then(|end| end.event.as_ref()).is_some())
    );
    let retired = generated(FilingStatus::MarriedJoint, LifeStage::Retired, ANSWERED);
    assert!(
        retired.contributions.is_empty(),
        "a retiree saves nothing from a salary"
    );
}

#[test]
fn the_state_named_is_where_the_plan_is_taxed_from_its_start() {
    let plan = generated(FilingStatus::Single, LifeStage::Working, ANSWERED);
    let lived = crate::engine::project::state_lived_in(&plan, START_YEAR);
    assert_eq!(lived, Some("or"));
    let nowhere = generated(FilingStatus::Single, LifeStage::Working, "");
    assert!(
        nowhere.residency.is_empty(),
        "another state is taxed federally alone"
    );
}

#[test]
fn a_pension_starts_at_its_age_or_at_once_for_someone_past_it() {
    let pension = |plan: &Plan| {
        let found = plan
            .income
            .iter()
            .find(|income| income.id == "pension-jordanexample-1");
        let found = found.expect("a pension");
        (found.amount, found.start.clone().expect("a start"))
    };
    let (amount, start) = pension(&generated(
        FilingStatus::Single,
        LifeStage::Working,
        ANSWERED,
    ));
    assert_eq!((amount, start.age), (Some(20_000), Some(60)));
    let past = ANSWERED.replace("birth = 1975", "birth = 1950");
    let (_, start) = pension(&generated(FilingStatus::Single, LifeStage::Retired, &past));
    assert_eq!(start.date.map(PlanDate::year), Some(START_YEAR));
}

fn expenses(body: &str) -> Vec<(String, i64)> {
    let plan = generated(FilingStatus::Single, LifeStage::Working, body);
    let spent = plan.expenses.iter();
    spent
        .map(|expense| (expense.id.clone(), expense.amount))
        .collect()
}

#[test]
fn spending_is_the_total_given_its_categories_or_most_of_the_salary() {
    let living = |amount: i64| vec![("living".to_owned(), amount)];
    assert_eq!(expenses("salary = 100000"), living(70_000));
    assert_eq!(
        expenses("salary = 100000\nspending = 50000"),
        living(50_000)
    );
    let parts = "spending_by_category = true\nspending = 50000\nspending_home = 24000\nspending_food = 9000";
    assert_eq!(
        expenses(parts),
        [("home".to_owned(), 24_000), ("food".to_owned(), 9_000)]
    );
    let nothing = "salary = 100000\nspending_by_category = true";
    assert_eq!(
        expenses(nothing),
        living(70_000),
        "no category given falls back"
    );
}

#[test]
fn a_typed_benefit_counts_only_where_the_figure_is_its_source() {
    let figure = generated(FilingStatus::Single, LifeStage::Working, ANSWERED);
    assert_eq!(benefit_of(&figure, "jordanexample-1").amount, Some(40_000));
    let from =
        |source: &str| ANSWERED.replace("\nbenefit_from = \"figure\"\n", &format!("\n{source}"));
    let estimated = generated(FilingStatus::Single, LifeStage::Working, &from(""));
    assert_eq!(
        benefit_of(&estimated, "jordanexample-1").amount,
        None,
        "a figure left behind by a switch to the estimate is not used"
    );
    let unread = "benefit_from = \"statement\"\n";
    let unread = generated(FilingStatus::Single, LifeStage::Working, &from(unread));
    assert_eq!(benefit_of(&unread, "jordanexample-1").amount, None);
    let person = &unread.household.people[0];
    assert!(
        !person.earnings.is_empty(),
        "with no statement yet it is estimated"
    );
}

#[test]
fn the_rest_of_the_answers_land_where_they_are_given() {
    let more = ANSWERED.to_owned()
        + "employer_match = 0.25\nemployer_match_up_to = 0.08\npartner_ira = 7000\n\
           partner_has_pension = true\npartner_pension_amount = 12000\npartner_pension_age = 62\n";
    let joint = generated(FilingStatus::MarriedJoint, LifeStage::Working, &more);
    let matched = joint.contributions.iter().find_map(|paid| {
        let matched = paid
            .matching
            .filter(|_| paid.id == "jordanexample-1-401k-match");
        matched.map(|matched| (matched.rate, matched.up_to))
    });
    assert_eq!(matched, Some((0.25, 0.08)));
    let ira = joint
        .accounts
        .iter()
        .find(|account| account.id == "alex-1-ira");
    assert_eq!(ira.map(|account| account.balance), Some(7_000));
    let pension = joint
        .income
        .iter()
        .find(|income| income.id == "pension-alex-1");
    let pension = pension.expect("the partner's pension");
    let start = pension.start.as_ref().expect("a start");
    assert_eq!((pension.amount, start.age), (Some(12_000), Some(62)));
    let parts = "spending_by_category = true\nspending_health = 8000\n\
                 spending_transport = 6000\nspending_other = 15000";
    assert_eq!(
        expenses(parts),
        [
            ("health".to_owned(), 8_000),
            ("transport".to_owned(), 6_000),
            ("other".to_owned(), 15_000)
        ]
    );
}

#[test]
fn an_answer_out_of_range_is_refused_by_name() {
    let refused = |answers: &str| {
        let answers = answers.parse().expect("a table");
        super::compose(answers, 2026, &TaxTables::embedded()).err()
    };
    let said = |reason: &str| Some(reason.to_owned());
    let born = "your birth year is from 1932 to 2025, not";
    assert_eq!(refused("birth = 2050"), said(&format!("{born} 2050")));
    assert_eq!(refused("birth = 75"), said(&format!("{born} 75")));
    assert_eq!(refused("birth = 1931-06-14"), said(&format!("{born} 1931")));
    for bound in [
        "birth = 1932",
        "birth = 2025",
        "claim_age = 62",
        "claim_age = 70",
    ] {
        assert_eq!(refused(bound), None, "{bound}");
    }
    assert_eq!(
        refused("claim_age = 75"),
        said("your claim age is from 62 to 70, not 75")
    );
    assert_eq!(refused("partner_claim_age = 75"), None, "no partner");
    assert_eq!(
        refused("filing = \"married-joint\"\npartner_claim_age = 75"),
        said("your partner's claim age is from 62 to 70, not 75")
    );
}

#[test]
fn an_answer_that_does_not_read_is_left_out_and_said() {
    let answers = "name = \"Sam\"\nbirth = \"July 1980\""
        .parse()
        .expect("a table");
    let (held, refused) = super::readable(answers);
    assert_eq!(held, "name = \"Sam\"".parse().expect("a table"));
    let refused = refused.expect("said");
    assert!(refused.contains("such as 1975-06-14"), "{refused}");
}
