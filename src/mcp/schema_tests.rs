//! The schema reference against the engine's closed vocabularies: every
//! spelling a plan may use is quoted in it.

use crate::engine::params::{Inflation, Source, TaxTables};
use crate::engine::plan::{AccountKind, Draw, FilingStatus, IncomeKind, Payer, TriggerBasis};

/// Asserts `text` quotes every word, as the schema reference writes a
/// closed set's spellings.
fn assert_quotes_every<'a>(text: &str, set: &str, words: impl IntoIterator<Item = &'a str>) {
    for word in words {
        assert!(
            text.contains(&format!("`\"{word}\"`")),
            "missing {set} {word}"
        );
    }
}

#[test]
fn schema_reference_names_the_full_vocabulary() {
    let text = include_str!("schema.md");
    let kinds = AccountKind::ALL.iter().map(|kind| kind.as_str());
    assert_quotes_every(text, "account kind", kinds);
    let kinds = IncomeKind::ALL.iter().map(|kind| kind.as_str());
    assert_quotes_every(text, "income kind", kinds);
    let payers = Payer::ALL.iter().map(|payer| payer.as_str());
    assert_quotes_every(text, "payer", payers);
    let statuses = FilingStatus::ALL.iter().map(|status| status.as_str());
    assert_quotes_every(text, "filing status", statuses);
    for basis in TriggerBasis::ALL {
        let key = format!("{} =", basis.as_str());
        assert!(text.contains(&key), "missing trigger basis {key}");
    }
    for marker in ["base =", "remove = true", "replace = true"] {
        assert!(text.contains(marker), "missing scenario marker {marker}");
    }
    let tables = TaxTables::embedded().params_for(2026, &Inflation::constant(0.0));
    for word in tables.states.keys().map(String::as_str) {
        assert!(text.contains(&format!("`{word}`")), "missing state {word}");
    }
    for word in Source::ALL.iter().map(|source| source.as_str()) {
        assert!(text.contains(&format!("`{word}`")), "missing source {word}");
    }
    for marker in ["[medicare]", "[[cliffs]]", "`magi_over`", "`prior_magi`"] {
        assert!(text.contains(marker), "missing cliff marker {marker}");
    }
    assert!(
        text.contains("[[contributions]]"),
        "missing the contributions table"
    );
    for marker in ["[market]", "`allocation`"] {
        assert!(text.contains(marker), "missing market marker {marker}");
    }
    assert_quotes_every(text, "draw", Draw::ALL.iter().map(|draw| draw.as_str()));
}
