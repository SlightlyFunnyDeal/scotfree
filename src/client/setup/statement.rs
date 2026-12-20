//! A Social Security statement read into the new-plan answers, before
//! there is a plan to record it on.

use toml::value::Datetime;
use toml::{Table, Value};

use crate::client::statement::recorded;
use crate::engine::statement;

use super::BenefitFrom;

/// Reads the statement `xml` into `answers` as the first person's, or the
/// partner's where `is_partner`: the birth date it states, the earnings it
/// records, and the statement as where their benefit comes from. Answers
/// what it recorded, for whom.
///
/// # Errors
///
/// Where the text is not a statement this build reads.
pub fn import(answers: &mut Table, is_partner: bool, xml: &str) -> Result<String, String> {
    let read = statement::parse(xml).map_err(|error| error.to_string())?;
    let key = |name: &str| {
        if is_partner {
            format!("partner_{name}")
        } else {
            name.to_owned()
        }
    };
    let birth: Datetime = (read.birth.0.to_string().parse())
        .map_err(|error: toml::value::DatetimeParseError| error.to_string())?;
    let earnings: Table = (read.earnings.iter())
        .map(|(year, amount)| (year.to_string(), Value::Integer(*amount)))
        .collect();
    answers.insert(key("birth"), Value::Datetime(birth));
    answers.insert(key("earnings"), Value::Table(earnings));
    answers.insert(key("benefit_from"), BenefitFrom::Statement.as_str().into());
    let named = answers.get(&key("name")).and_then(Value::as_str);
    let name = named.filter(|name| !name.trim().is_empty());
    let name = name.unwrap_or(if is_partner { "your partner" } else { "you" });
    Ok(format!(
        "{}; birth date set to {}",
        recorded(name, &read),
        read.birth.0
    ))
}

#[cfg(test)]
mod tests {
    use crate::engine::params::TaxTables;
    use crate::engine::plan::FilingStatus;
    use crate::engine::project::validate_plan;

    use super::*;
    use crate::client::setup::compose;

    const XML: &str = include_str!("../../../tests/fixtures/statement.xml");

    #[test]
    fn a_statement_makes_a_plan_whose_person_carries_its_birth_and_earnings() {
        let mut answers = Table::new();
        answers.insert("name".to_owned(), "Jordan".into());
        answers.insert("birth".to_owned(), Value::Integer(1980));
        answers.insert("salary".to_owned(), Value::Integer(90_000));
        let said = import(&mut answers, false, XML).expect("a statement");
        assert!(
            said.starts_with("recorded 3 years of earnings for Jordan"),
            "{said}"
        );
        let read = statement::parse(XML).expect("parses");
        let tables = TaxTables::embedded();
        let (plan, _) = compose(answers, 2026, &tables).expect("a plan");
        let person = &plan.household.people[0];
        assert_eq!(person.birth, read.birth);
        assert_eq!(person.earnings, read.earnings);
        assert_eq!(validate_plan(&plan, &tables), []);
    }

    #[test]
    fn a_partner_s_statement_is_the_partner_s() {
        let mut answers = Table::new();
        let filing = FilingStatus::MarriedJoint.as_str();
        answers.insert("filing".to_owned(), filing.into());
        import(&mut answers, true, XML).expect("a statement");
        assert!(answers.contains_key("partner_earnings"));
        assert!(!answers.contains_key("earnings"));
        let (plan, _) = compose(answers, 2026, &TaxTables::embedded()).expect("a plan");
        assert!(!plan.household.people[1].earnings.is_empty());
    }

    #[test]
    fn text_that_is_not_a_statement_is_refused_and_changes_nothing() {
        let mut answers = Table::new();
        assert!(import(&mut answers, false, "<xml/>").is_err());
        assert!(answers.is_empty());
    }
}
