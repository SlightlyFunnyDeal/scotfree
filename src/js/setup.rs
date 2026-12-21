//! A first plan from the new-plan questions, asked a step at a time.

use crate::client::draft::Draft;
use crate::client::forms::Form;
use crate::client::setup::steps::{
    self, CHECK, FEATURES, FEW_OFFERS, FINISH, Step, StepPlace, WELCOME,
};
use crate::client::setup::{self, FIELDS, STEPS, SetupAnswers, blank_plan, starting_answers};
use crate::engine::plan::{Item, Plan};
use serde::Serialize;
use wasm_bindgen::prelude::{JsError, JsValue, wasm_bindgen};

use crate::client::forms::edit::Entry;
use crate::js::{refused, reply, tables, to_js};

static FORM: Form = Form::tool::<SetupAnswers>("New plan", FIELDS);

/// The plan the answers made, and the name it is offered under.
#[derive(Serialize, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewPlanMade {
    /// The plan as canonical TOML.
    pub text: String,
    /// A file name for it, without its extension: its first person's name.
    pub name: String,
}

/// The new-plan answers, held over a plan no one sees until they make one.
pub struct NewPlan {
    draft: Draft,
    editor: Entry,
    today: i16,
}

impl NewPlan {
    /// The questions answered as `answers` holds, as of `today`.
    ///
    /// # Errors
    ///
    /// Where the answers do not read.
    pub fn new(answers: Option<&str>, today: i16) -> Result<Self, String> {
        let host = Plan::from_toml_str(&blank_plan(today)).map_err(|error| error.to_string())?;
        let mut draft = Draft::new(host, false);
        let answers = match answers {
            Some(text) => toml::from_str(text).map_err(|error| error.to_string())?,
            None => starting_answers(),
        };
        draft.set_answers::<SetupAnswers>(answers);
        let editor = Entry::open(FORM, &draft, Some(0));
        Ok(Self {
            draft,
            editor,
            today,
        })
    }

    /// What has been answered, as TOML text to keep.
    ///
    /// # Errors
    ///
    /// Where the answers do not serialize.
    pub fn answers(&self) -> Result<String, String> {
        toml::to_string(self.editor.edit().snapshot()).map_err(|error| error.to_string())
    }

    /// The plan the answers make.
    ///
    /// # Errors
    ///
    /// Where a field does not yet hold a value, or the answers make no plan.
    pub fn create(&mut self) -> Result<NewPlanMade, String> {
        self.editor.edit_mut().apply(&mut self.draft, None)?;
        let answers = self.draft.answers::<SetupAnswers>();
        let (plan, _) = setup::compose(answers, self.today, tables())?;
        let name = plan.household.people[0].display_name().to_owned();
        let text = plan.to_toml_string().map_err(|error| error.to_string())?;
        Ok(NewPlanMade { text, name })
    }

    /// The steps asked of the answers as they stand.
    fn asked(&self) -> Vec<&'static Step> {
        steps::asked(self.editor.edit().snapshot())
    }

    /// Where the step `slug` stands among those asked; none where it is
    /// not asked.
    #[must_use]
    pub fn around(&self, slug: &str) -> Option<StepPlace> {
        steps::around(&self.asked(), slug)
    }

    /// Reads the statement `xml` into the answers as the partner's where
    /// `is_partner`, else as the first person's, answering what it read.
    /// The answers are reopened from what is typed so far, so nothing typed
    /// is lost.
    ///
    /// # Errors
    ///
    /// Where the text is not a statement.
    pub fn import_statement(&mut self, is_partner: bool, xml: &str) -> Result<String, String> {
        let mut answers = self.editor.edit().snapshot().clone();
        let said = setup::statement::import(&mut answers, is_partner, xml)?;
        self.draft.set_answers::<SetupAnswers>(answers);
        self.editor = Entry::open(FORM, &self.draft, Some(0));
        Ok(said)
    }
}

/// The new-plan questions, answered a field at a time.
#[expect(
    missing_debug_implementations,
    reason = "an opaque handle JavaScript holds and cannot print"
)]
#[wasm_bindgen(js_name = NewPlan)]
pub struct JsNewPlan(NewPlan);

#[wasm_bindgen(js_class = NewPlan)]
impl JsNewPlan {
    /// The questions answered as `answers` holds - the text the `answers`
    /// getter gave, or none - as of the calendar year `today`.
    ///
    /// # Errors
    ///
    /// Where the answers do not read.
    #[wasm_bindgen(constructor)]
    pub fn new(answers: Option<String>, today: i16) -> Result<JsNewPlan, JsError> {
        NewPlan::new(answers.as_deref(), today)
            .map(Self)
            .map_err(refused)
    }

    /// Every field on show, `focused` the key of the one being typed into.
    ///
    /// # Errors
    ///
    /// Where the fields do not convert.
    #[wasm_bindgen(unchecked_return_type = "FieldView[]")]
    pub fn view(&mut self, focused: Option<String>) -> Result<JsValue, JsError> {
        let NewPlan { draft, editor, .. } = &mut self.0;
        to_js(&crate::js::view::view(editor, draft, focused.as_deref()))
    }

    /// Writes `text` into the field `key`, the row at `place` of a list.
    ///
    /// # Errors
    ///
    /// Where there is no such field, or it is not typed or picked.
    pub fn set(&mut self, key: &str, place: Option<usize>, text: &str) -> Result<(), JsError> {
        self.0.editor.set(key, place, text).map_err(refused)
    }

    /// Ticks or clears the flag or tick `key`.
    ///
    /// # Errors
    ///
    /// Where there is no such field, or it is not ticked.
    pub fn tick(
        &mut self,
        key: &str,
        #[wasm_bindgen(js_name = isTicked)] is_ticked: bool,
    ) -> Result<(), JsError> {
        self.0.editor.tick(key, is_ticked).map_err(refused)
    }

    /// Writes `text` into `part` of the trigger `key`.
    ///
    /// # Errors
    ///
    /// Where there is no such trigger, or a trigger no such part.
    #[wasm_bindgen(js_name = setTrigger)]
    pub fn set_trigger(&mut self, key: &str, part: &str, text: &str) -> Result<(), JsError> {
        self.0.editor.set_trigger(key, part, text).map_err(refused)
    }

    /// What has been answered, as text a new `NewPlan` reads back.
    ///
    /// # Errors
    ///
    /// Where the answers do not serialize.
    #[wasm_bindgen(getter)]
    pub fn answers(&self) -> Result<String, JsError> {
        self.0.answers().map_err(refused)
    }

    /// The steps asked of the answers as they stand.
    ///
    /// # Errors
    ///
    /// Where they do not convert.
    #[wasm_bindgen(unchecked_return_type = "Step[]")]
    pub fn asked(&self) -> Result<JsValue, JsError> {
        to_js(&self.0.asked())
    }

    /// The sections of the steps asked, each once, in order.
    #[must_use]
    pub fn sections(&self) -> Vec<String> {
        let asked = self.0.asked();
        steps::sections(&asked)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// Where the step `slug` stands among those asked; null where it is
    /// not asked.
    ///
    /// # Errors
    ///
    /// Where it does not convert.
    #[wasm_bindgen(unchecked_return_type = "StepPlace | null")]
    pub fn around(&self, slug: &str) -> Result<JsValue, JsError> {
        to_js(&self.0.around(slug))
    }

    /// The first step asked that is not among those `seen`, which a changed
    /// answer newly asks; none where there is none.
    #[wasm_bindgen(js_name = followUp)]
    #[must_use]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "an array crosses the boundary owned"
    )]
    pub fn follow_up(&self, seen: Vec<String>) -> Option<String> {
        steps::follow_up(&seen, &self.0.asked()).map(|step| step.slug.to_owned())
    }

    /// The plan the answers make, and a name to offer it under.
    ///
    /// # Errors
    ///
    /// Where a field does not yet hold a value, or the answers make no plan.
    #[wasm_bindgen(unchecked_return_type = "NewPlanMade")]
    pub fn create(&mut self) -> Result<JsValue, JsError> {
        reply(self.0.create())
    }

    /// Reads the Social Security statement `xml` into the answers, the
    /// partner's where `isPartner`, answering what it recorded.
    ///
    /// # Errors
    ///
    /// Where the text is not a statement.
    #[wasm_bindgen(js_name = importStatement)]
    pub fn import_statement(
        &mut self,
        #[wasm_bindgen(js_name = isPartner)] is_partner: bool,
        xml: &str,
    ) -> Result<String, JsError> {
        self.0.import_statement(is_partner, xml).map_err(refused)
    }
}

/// The steps the new-plan questions are asked in.
///
/// # Errors
///
/// Where they do not convert.
#[wasm_bindgen(js_name = setupSteps, unchecked_return_type = "Step[]")]
pub fn setup_steps() -> Result<JsValue, JsError> {
    to_js(&STEPS)
}

/// The benefit's source, as the answers keep it, that a statement is
/// uploaded for.
#[wasm_bindgen(js_name = setupStatementSource)]
#[must_use]
pub fn setup_statement_source() -> String {
    setup::BenefitFrom::Statement.as_str().to_owned()
}

/// What the welcome says before anything is asked.
///
/// # Errors
///
/// Where it does not convert.
#[wasm_bindgen(js_name = setupWelcome, unchecked_return_type = "Screen")]
pub fn setup_welcome() -> Result<JsValue, JsError> {
    to_js(&WELCOME)
}

/// What the check says over the answers it reads back.
///
/// # Errors
///
/// Where it does not convert.
#[wasm_bindgen(js_name = setupCheck, unchecked_return_type = "Screen")]
pub fn setup_check() -> Result<JsValue, JsError> {
    to_js(&CHECK)
}

/// What the finish says over the plan just made.
///
/// # Errors
///
/// Where it does not convert.
#[wasm_bindgen(js_name = setupFinish, unchecked_return_type = "Screen")]
pub fn setup_finish() -> Result<JsValue, JsError> {
    to_js(&FINISH)
}

/// The most offers a choice is laid out as a column of.
#[wasm_bindgen(js_name = setupFewOffers)]
#[must_use]
pub fn setup_few_offers() -> usize {
    FEW_OFFERS
}

/// What the welcome says the planner does, each a heading and its line.
///
/// # Errors
///
/// Where they do not convert.
#[wasm_bindgen(js_name = setupFeatures, unchecked_return_type = "[string, string][]")]
pub fn setup_features() -> Result<JsValue, JsError> {
    to_js(&FEATURES)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::engine::project::validate_plan;

    use super::*;
    use crate::js::document::Document;

    const STATEMENT: &str = include_str!("../../tests/fixtures/statement.xml");

    const TODAY: i16 = 2026;

    #[test]
    fn answers_kept_as_text_read_back_as_they_were() {
        let mut first = NewPlan::new(None, TODAY).expect("blank");
        first.editor.set("name", None, "Jordan").expect("a field");
        first.editor.set("birth", None, "1975").expect("a field");
        let kept = first.answers().expect("serializes");
        let second = NewPlan::new(Some(&kept), TODAY).expect("reads");
        assert_eq!(second.answers().expect("serializes"), kept);
    }

    #[test]
    fn the_answers_make_a_plan_that_passes_the_gate() {
        let mut new_plan = NewPlan::new(None, TODAY).expect("blank");
        new_plan
            .editor
            .set("name", None, "Jordan")
            .expect("a field");
        let made = new_plan.create().expect("a plan");
        assert_eq!(made.name, "Jordan");
        let plan = Plan::from_toml_str(&made.text).expect("parses");
        assert_eq!(validate_plan(&plan, tables()), []);
    }

    #[test]
    fn a_statement_read_into_the_answers_keeps_what_was_typed() {
        let mut new_plan = NewPlan::new(None, TODAY).expect("blank");
        new_plan
            .editor
            .set("name", None, "Jordan")
            .expect("a field");
        let said = new_plan.import_statement(false, STATEMENT).expect("read");
        assert!(
            said.starts_with("recorded 3 years of earnings for Jordan"),
            "{said}"
        );
        let made = new_plan.create().expect("a plan");
        assert_eq!(made.name, "Jordan");
        let plan = Plan::from_toml_str(&made.text).expect("parses");
        assert_eq!(plan.household.people[0].earnings.len(), 3);
        assert_eq!(validate_plan(&plan, tables()), []);
        assert!(new_plan.import_statement(true, "<xml/>").is_err());
    }

    fn born_as_the_statement_says(text: &str) -> Document {
        let text = text.replace("1970-07-02", "1975-06-14");
        Document::open("/plan.toml", &mut |_: &Path| Ok(text.clone())).expect("opens")
    }

    #[test]
    fn a_statement_is_recorded_as_one_step_of_history() {
        let mut document = born_as_the_statement_says(&blank_plan(TODAY));
        let said = document
            .import_earnings(0, "me", STATEMENT)
            .expect("recorded");
        assert!(said.starts_with("recorded 3 years of earnings for"));
        assert_eq!(document.draft().plan.household.people[0].earnings.len(), 3);
        assert!(document.undo());
        assert!(
            document.draft().plan.household.people[0]
                .earnings
                .is_empty()
        );
        assert!(document.import_earnings(0, "Alex", STATEMENT).is_err());
        assert!(document.import_earnings(1, "me", STATEMENT).is_err());
    }

    #[test]
    fn a_scenario_records_no_statement() {
        let scenario = "schema = 1\nbase = \"/base.toml\"\n";
        let base = blank_plan(TODAY).replace("1970-07-02", "1975-06-14");
        let mut read = |path: &Path| {
            Ok(if path == Path::new("/base.toml") {
                base.clone()
            } else {
                scenario.to_owned()
            })
        };
        let mut document = Document::open("/early.toml", &mut read).expect("opens");
        assert!(document.import_earnings(0, "me", STATEMENT).is_err());
    }

    #[test]
    fn the_steps_asked_follow_what_is_typed_before_it_is_applied() {
        let mut new_plan = NewPlan::new(None, TODAY).expect("blank");
        assert_eq!(new_plan.around("partner-name"), None);
        new_plan
            .editor
            .set("filing", None, "married-joint")
            .expect("a field");
        let partner = new_plan.around("partner-name").expect("asked");
        assert_eq!(partner.before, Some("birth"));
    }
}
