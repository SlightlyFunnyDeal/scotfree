//! The Retirement Date tool for a page: each age one person could retire
//! at, in both dollar bases, beside who retires and the target the draft
//! holds, and the chosen age taken into the draft or written as a scenario.

use crate::client::forms::Form;
use crate::client::forms::details::{self, ReadRow};
use crate::client::forms::edit::Entry;
use crate::client::present::MoneyForm;
use crate::client::searches::page_refusal;
use crate::client::searches::retirement::{
    ABOUT, Answers, FIELDS, Found, NOTHING_SEARCHED, answers_in, option_columns, search, taken,
};
use crate::engine::market::{History, Progress};
use crate::engine::optimize::{RetirementAge, apply_retirement, retirement_event};
use crate::engine::plan::{Plan, overlay_of};
use serde::Serialize;
use std::cell::RefCell;
use wasm_bindgen::prelude::{JsError, JsValue, wasm_bindgen};

use crate::js::document::Document;
use crate::js::edits::JsEditor;
use crate::js::searches::gated;
use crate::js::{Bases, JsDocument, refused, reply, tables, to_js};

static FORM: Form = Form::tool::<Answers>("Search", FIELDS);

/// Retiring at one age.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RetirementOption {
    /// The whole age, which the address holds it by.
    pub age: u8,
    /// What its row is called: the age, marked where it is the plan's own.
    pub label: String,
    /// Whether it lasts, its success, what it ends with against the plan,
    /// and the plan's figures at it.
    pub figures: Bases<Vec<String>>,
    /// What is asked before it is taken into the plan searched.
    pub question: String,
}

/// Every age tried, beside the plan as it stands.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RetirementOptions {
    /// The age, whether it lasts, its success, against the plan, then each
    /// figure.
    pub columns: Vec<&'static str>,
    /// What the plan's own row is called: `Current (62)`.
    pub current: String,
    /// The plan's cells as it stands.
    pub baseline: Bases<Vec<String>>,
    /// Every age tried, youngest first.
    pub options: Vec<RetirementOption>,
    /// The age highlighted where the address names none: the earliest at
    /// the target, else the earliest lasting, else the first.
    pub leading: u8,
    /// The earliest ages, in a line.
    pub headline: String,
    /// Who retires with the person searched, where anyone does.
    pub note: Option<String>,
}

impl RetirementOptions {
    fn new(plan: &Plan, found: &Found) -> Self {
        let ages = &found.search.ages;
        let option = |tried: &RetirementAge| RetirementOption {
            age: tried.age,
            label: found.age_label(tried),
            figures: Bases::of(|nominal| found.cells(tried, !nominal, MoneyForm::Full)),
            question: found.take_question(tried, plan),
        };
        Self {
            columns: option_columns(),
            current: found.current_label(),
            baseline: Bases::of(|nominal| found.plan_cells(!nominal, MoneyForm::Full)),
            options: ages.iter().map(option).collect(),
            leading: ages.get(found.leading()).map_or(0, |it| it.age),
            headline: found.headline(),
            note: found.note(plan),
        }
    }
}

thread_local! {
    /// The last search, by the plan text and person it ran over: a new
    /// target alone reads its ages again.
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy asks for the `const` this has with some versions of the Android NDK"
        )
    )]
    static LAST: RefCell<Option<(String, String, Found)>> = const { RefCell::new(None) };
}

/// Each age `person` could retire at in `text`, a plan, held to `success`
/// of its random markets: the last search's ages, where it ran over the
/// same text and person.
///
/// # Errors
///
/// Where the plan does not pass the gate, or the search refuses it.
pub fn retirement(text: &str, person: &str, success: f64) -> Result<RetirementOptions, String> {
    let plan = gated(text)?;
    let found = LAST.with_borrow_mut(|last| {
        if let Some((searched, owner, found)) = last.as_ref()
            && searched == text
            && owner == person
        {
            return found.retargeted(success);
        }
        let asked = (person, success);
        let found = search(
            &plan,
            tables(),
            History::embedded(),
            asked,
            &Progress::default(),
        )?;
        *last = Some((text.to_owned(), person.to_owned(), found.clone()));
        Ok(found)
    });
    Ok(RetirementOptions::new(&plan, &found.map_err(page_refusal)?))
}

/// What the Retirement Date tool says of itself.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RetirementWords {
    /// What the tool is for, in a line.
    pub about: &'static str,
    /// Before anything is searched.
    pub nothing_searched: &'static str,
}

impl Document {
    /// Who retires and the target share open in their form.
    #[must_use]
    pub fn retirement_form(&self) -> Entry {
        Entry::open(FORM, self.draft(), Some(0))
    }

    /// Holds what `editor` was given as who retires and the target, beside
    /// the plan and outside its history.
    ///
    /// # Errors
    ///
    /// Why they were not held, in the form's words.
    pub fn apply_retirement_form(&mut self, editor: &mut Entry) -> Result<(), String> {
        self.hold(editor)
    }

    /// Who a search retires and the target share it is handed.
    #[must_use]
    pub fn retirement_answers(&self) -> (String, f64) {
        let draft = self.draft();
        answers_in(&draft.plan, draft.answers::<Answers>())
    }

    /// Who retires and the target read out, each label beside what it
    /// holds.
    #[must_use]
    pub fn retirement_read(&self) -> Vec<ReadRow> {
        let answers = self.draft().answers::<Answers>();
        details::rows(&FORM, &answers, &self.draft().plan)
    }

    /// Who retires and the event their retirement is, as the draft holds
    /// them now.
    fn retiring(&self) -> Result<(String, String), String> {
        let (person, _) = self.retirement_answers();
        let plan = &self.draft().plan;
        let event = retirement_event(plan, &person).map_err(page_refusal)?;
        Ok((event.to_owned(), person))
    }

    /// Takes retiring the person searched at `age` into the draft as one
    /// step of history, answering what was taken.
    ///
    /// # Errors
    ///
    /// Where the search refuses who retires, or the draft is read-only.
    pub fn take_retirement(&mut self, age: u8) -> Result<String, String> {
        let (event, owner) = self.retiring()?;
        self.step(|plan| {
            apply_retirement(plan, &event, &owner, age);
            Ok(taken(plan.person_name(&owner), age))
        })
    }

    /// Retiring the person searched at `age` as a scenario to be written at
    /// `out`, its `base` the document's file.
    ///
    /// # Errors
    ///
    /// Where the search refuses who retires, the draft has unsaved edits,
    /// `out` is a file the document was resolved from, or the scenario
    /// does not serialize.
    pub fn retirement_scenario(&self, out: &str, age: u8) -> Result<String, String> {
        let (event, owner) = self.retiring()?;
        let base = self.scenario_base(out)?;
        overlay_of(&base, &self.draft().plan, |plan| {
            apply_retirement(plan, &event, &owner, age);
        })
        .map_err(|error| error.to_string())
    }
}

#[wasm_bindgen(js_class = Document)]
impl JsDocument {
    /// Who retires and the Retirement Date target open in their form.
    #[wasm_bindgen(js_name = retirementForm)]
    #[must_use]
    pub fn retirement_form(&self) -> JsEditor {
        JsEditor(self.0.retirement_form())
    }

    /// Holds what `editor` was given as who retires and the target,
    /// outside the draft's history.
    ///
    /// # Errors
    ///
    /// Why they were not held, in the form's words.
    #[wasm_bindgen(js_name = applyRetirementForm)]
    pub fn apply_retirement_form(&mut self, editor: &mut JsEditor) -> Result<(), JsError> {
        self.0.apply_retirement_form(&mut editor.0).map_err(refused)
    }

    /// The person a retirement search is handed.
    #[wasm_bindgen(getter, js_name = retirementPerson)]
    #[must_use]
    pub fn retirement_person(&self) -> String {
        self.0.retirement_answers().0
    }

    /// The target share a retirement search is handed.
    #[wasm_bindgen(getter, js_name = retirementShare)]
    #[must_use]
    pub fn retirement_share(&self) -> f64 {
        self.0.retirement_answers().1
    }

    /// Who retires and the target read out: each label beside what it
    /// holds.
    ///
    /// # Errors
    ///
    /// Where the rows do not convert.
    #[wasm_bindgen(js_name = retirementRead, unchecked_return_type = "ReadRow[]")]
    pub fn retirement_read(&self) -> Result<JsValue, JsError> {
        to_js(&self.0.retirement_read())
    }

    /// Takes retiring the person searched at `age` into the draft as one
    /// step of history, answering what was taken.
    ///
    /// # Errors
    ///
    /// Where the search refuses who retires, or the draft is read-only.
    #[wasm_bindgen(js_name = takeRetirement)]
    pub fn take_retirement(&mut self, age: u8) -> Result<String, JsError> {
        self.0.take_retirement(age).map_err(refused)
    }

    /// Retiring the person searched at `age` as a scenario to be written at
    /// `out`, its `base` the document's file.
    ///
    /// # Errors
    ///
    /// Where the search refuses who retires, the draft has unsaved edits,
    /// `out` is a file the document was made from, or the scenario does not
    /// serialize.
    #[wasm_bindgen(js_name = retirementScenario)]
    pub fn retirement_scenario(&self, out: &str, age: u8) -> Result<String, JsError> {
        self.0.retirement_scenario(out, age).map_err(refused)
    }
}

/// What the Retirement Date tool says of itself.
///
/// # Errors
///
/// Where the words do not convert.
#[wasm_bindgen(js_name = retirementWords, unchecked_return_type = "RetirementWords")]
pub fn retirement_words() -> Result<JsValue, JsError> {
    to_js(&RetirementWords {
        about: ABOUT,
        nothing_searched: NOTHING_SEARCHED,
    })
}

/// Each age `person` could retire at in `plan`, held to `success` of its
/// random markets.
///
/// # Errors
///
/// Where the plan does not pass the gate, or the search refuses it.
#[wasm_bindgen(js_name = retirement, unchecked_return_type = "RetirementOptions")]
pub fn js_retirement(plan: &str, person: &str, success: f64) -> Result<JsValue, JsError> {
    reply(retirement(plan, person, success))
}

#[cfg(test)]
mod tests {
    use crate::client::searches::retirement::tests::found;
    use crate::client::setup::examples::named;

    use super::*;

    /// The couple run through fewer markets, which a search of them is
    /// quick over.
    fn example() -> String {
        let text = named("mid-career-couple.toml").expect("the example").2;
        format!("{text}\n[market.monte_carlo]\ntrials = 40\n")
    }

    fn opened() -> Document {
        let mut read = |_: &std::path::Path| Ok(example());
        Document::open("/plan.toml", &mut read).expect("opens")
    }

    #[test]
    fn each_age_is_keyed_and_tabled_and_asked_about_in_words() {
        // Marcus's salary ending on Priya's retirement, so he retires with her.
        let together =
            example().replacen(r#"event = "retire-marcus""#, r#"event = "retire-priya""#, 1);
        let plan = Plan::from_toml_str(&together).expect("parses");
        let mut found = found(&[(58, false, 0.4), (62, true, 0.95)]);
        found.search.others = vec!["marcus".to_owned()];
        let reply = RetirementOptions::new(&plan, &found);
        assert_eq!(reply.columns, option_columns());
        assert_eq!(reply.current, "Current (62)");
        assert_eq!(
            reply.baseline.today,
            found.plan_cells(true, MoneyForm::Full)
        );
        assert_eq!(
            reply.baseline.nominal,
            found.plan_cells(false, MoneyForm::Full)
        );
        let [early, own] = &reply.options[..] else {
            panic!("two ages, {:?}", reply.options);
        };
        assert_eq!((early.age, early.label.as_str()), (58, "58"));
        assert_eq!((own.age, own.label.as_str()), (62, "62 (plan)"));
        let tried = &found.search.ages[0];
        assert_eq!(
            early.figures.today,
            found.cells(tried, true, MoneyForm::Full)
        );
        assert_eq!(
            early.figures.nominal,
            found.cells(tried, false, MoneyForm::Full)
        );
        assert!(
            early.question.starts_with("Retire Priya at 58?"),
            "{}",
            early.question
        );
        assert_eq!(reply.leading, 62);
        assert_eq!(reply.headline, found.headline());
        assert_eq!(reply.note, found.note(&plan));
        assert!(reply.note.is_some());
        assert!(retirement(&example(), "nobody", 0.9).is_err());
    }

    #[test]
    fn who_retires_and_the_target_are_held_beside_the_draft_and_read_out() {
        let mut document = opened();
        assert_eq!(document.retirement_answers(), ("priya".to_owned(), 0.9));
        let mut editor = document.retirement_form();
        editor.set("person", None, "marcus").expect("a field");
        editor.set("success", None, "75%").expect("a field");
        document.apply_retirement_form(&mut editor).expect("held");
        assert_eq!(document.retirement_answers(), ("marcus".to_owned(), 0.75));
        assert!(!document.draft().is_dirty() && !document.draft().can_undo());
        let read = document.retirement_read();
        assert_eq!(read[0].label, "Who retires");
    }

    #[test]
    fn an_age_is_taken_as_one_step_and_written_over_the_saved_file() {
        let mut document = opened();
        let said = document.take_retirement(58).expect("taken");
        assert_eq!(said, "Priya now retires at 58");
        let event = &document.draft().plan.events[0];
        assert_eq!(
            (event.trigger.age, event.trigger.owner.as_deref()),
            (Some(58), Some("priya"))
        );
        assert!(document.draft().can_undo());
        document.save(&mut |_| Ok(())).expect("saved");
        let scenario = document
            .retirement_scenario("/retire.toml", 57)
            .expect("written");
        assert!(scenario.contains("base = \"plan.toml\""), "{scenario}");
        assert!(scenario.contains("id = \"retire-priya\""), "{scenario}");
        assert!(document.undo());
    }

    #[test]
    fn a_new_target_alone_reads_the_last_search_s_ages_again() {
        let text = example().replace("trials = 40", "trials = 4");
        let first = retirement(&text, "priya", 0.9).expect("searched");
        let plan = Plan::from_toml_str(&text).expect("parses");
        let asked = ("priya", 0.5);
        let fresh = search(
            &plan,
            tables(),
            History::embedded(),
            asked,
            &Progress::default(),
        );
        let fresh = RetirementOptions::new(&plan, &fresh.expect("searched"));
        let second = retirement(&text, "priya", 0.5).expect("read again");
        assert_eq!(format!("{second:?}"), format!("{fresh:?}"));
        // Kept to its first age, so an answer drawn from it says so.
        LAST.with_borrow_mut(|last| last.as_mut().expect("kept").2.search.ages.truncate(1));
        let retargeted = retirement(&text, "priya", 0.5).expect("read again");
        assert_eq!(retargeted.options.len(), 1);
        assert_eq!(retargeted.options[0].age, first.options[0].age);
        let other = retirement(&format!("{text}\n"), "priya", 0.5).expect("searched");
        assert_eq!(other.options.len(), first.options.len());
    }
}
