import {
  Link,
  Navigate,
  useNavigate,
  useParams,
  useSearch,
} from "@tanstack/react-router";
import {
  type FieldView,
  NewPlan,
  type Step as SetupStep,
  setupStatementSource,
  setupSteps,
} from "@wasm/scotfree.js";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { CheckAnswers } from "@/onboarding/check";
import { Choices } from "@/onboarding/choices";
import { SectionRail } from "@/onboarding/rail";
import {
  around,
  CHECK,
  FEW_OFFERS,
  keepAnswers,
  keptAnswers,
  stepsAsked,
  WELCOME,
} from "@/onboarding/steps";
import { Welcome } from "@/onboarding/welcome";
import { Field } from "@/plan/fields";
import { StatementPicker } from "@/plan/import-statement";
import { fieldId, landOnField } from "@/plan/search";

/** The benefit's source as the answers keep it when read from a statement. */
const STATEMENT = setupStatementSource();

/** The answers kept this tab, or none where they no longer read. */
function resume(): NewPlan {
  const today = new Date().getFullYear();
  try {
    return new NewPlan(keptAnswers(sessionStorage), today);
  } catch {
    return new NewPlan(null, today);
  }
}

/** What every step shares: the answers, what is on show, and the steps asked. */
export interface Answering {
  answers: NewPlan;
  asked: SetupStep[];
  /** Every step, the check among them. */
  steps: SetupStep[];
  views: FieldView[];
  changed: () => void;
  focus: (key: string | null) => void;
  /** Forgets the answers and goes to the Overview. */
  leave: () => void;
  /** Forgets the answers and goes to the finish, the plan made. */
  finish: () => void;
}

/** The new-plan questions a step at a time, then read back to be made. */
export function NewPlanPage() {
  const { step } = useParams({ from: "/new/$step" });
  const navigate = useNavigate();
  const [answers] = useState(resume);
  const [changes, setChanges] = useState(0);
  const [focused, setFocused] = useState<string | null>(null);
  const steps = useMemo(() => setupSteps(), []);
  const views = useMemo(
    () => answers.view(focused ?? undefined),
    // The answers change in place; the count says when.
    [answers, focused, changes],
  );
  const asked = stepsAsked(steps, new Set(views.map((view) => view.key)));
  const answering: Answering = {
    answers,
    asked,
    steps,
    views,
    changed: () => {
      keepAnswers(sessionStorage, answers.answers);
      setChanges((count) => count + 1);
    },
    focus: setFocused,
    leave: () => {
      keepAnswers(sessionStorage, null);
      void navigate({ to: "/overview" });
    },
    finish: () => {
      keepAnswers(sessionStorage, null);
      void navigate({ to: "/new/finish" });
    },
  };

  if (step === WELCOME) return <Welcome />;
  if (step === CHECK) return <CheckAnswers answering={answering} />;
  const shown = asked.find((each) => each.slug === step);
  if (!shown) {
    const first = asked.find((each) => each.slug !== WELCOME);
    return <Navigate to="/new/$step" params={{ step: first?.slug ?? CHECK }} />;
  }
  return <Step step={shown} answering={answering} />;
}

/** A field as the step asks it: a few offers as cards, else the form's own control. */
function Asked({ view, answering }: { view: FieldView; answering: Answering }) {
  const props = {
    view,
    editor: answering.answers,
    changed: answering.changed,
    focus: answering.focus,
  };
  const isFew = view.control === "choice" && view.offers.length <= FEW_OFFERS;
  const isPartner = view.key.startsWith("partner_");
  return (
    <>
      {isFew ? <Choices {...props} /> : <Field {...props} />}
      {view.key.endsWith("benefit_from") && view.text === STATEMENT && (
        <div className="flex flex-wrap items-center gap-3">
          <StatementPicker
            label={
              isPartner
                ? "Upload your partner's statement"
                : "Upload your statement"
            }
            read={(xml) => {
              const said = answering.answers.importStatement(isPartner, xml);
              answering.changed();
              return said;
            }}
          />
        </div>
      )}
    </>
  );
}

function Step({ step, answering }: { step: SetupStep; answering: Answering }) {
  const { field } = useSearch({ from: "/new/$step" });
  const navigate = useNavigate();
  const { asked, views } = answering;
  const { place, count, before, after } = around(asked, step.slug);

  useEffect(() => {
    if (field !== undefined) landOnField(document, field);
  }, [field]);

  return (
    <section className="max-w-prose space-y-6">
      <SectionRail answering={answering} current={step.section} />
      <div className="space-y-2">
        <p className="text-muted-foreground text-sm">
          New plan · step {place} of {count}
        </p>
        <h1 className="text-2xl font-semibold tracking-tight">{step.title}</h1>
        <p className="text-muted-foreground">{step.lead}</p>
      </div>
      <form
        className="space-y-5"
        onSubmit={(event) => {
          event.preventDefault();
          const next = field === undefined ? after : CHECK;
          void navigate({ to: "/new/$step", params: { step: next ?? CHECK } });
        }}
      >
        {views
          .filter((view) => step.keys.includes(view.key))
          .map((view) => (
            <Asked key={fieldId(view)} view={view} answering={answering} />
          ))}
        <div className="flex flex-wrap gap-2 pt-2">
          <Button type="submit">Continue</Button>
          {before && (
            <Button variant="outline" asChild>
              <Link to="/new/$step" params={{ step: before }}>
                Back
              </Link>
            </Button>
          )}
          <Button type="button" variant="ghost" onClick={answering.leave}>
            Cancel
          </Button>
        </div>
      </form>
    </section>
  );
}
