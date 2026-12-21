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
  setupFewOffers,
  setupStatementSource,
} from "@wasm/scotfree.js";
import { useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { CheckAnswers } from "@/onboarding/check";
import { Choices } from "@/onboarding/choices";
import { SectionRail } from "@/onboarding/rail";
import { CHECK, keepAnswers, keptAnswers, WELCOME } from "@/onboarding/steps";
import { Welcome } from "@/onboarding/welcome";
import { Field } from "@/plan/fields";
import { StatementPicker } from "@/plan/import-statement";
import { fieldId, landOnField } from "@/plan/search";

/** The benefit's source as the answers keep it when read from a statement. */
const STATEMENT = setupStatementSource();

/** A pick with this many offers or fewer is laid out as cards to choose from. */
const FEW_OFFERS = setupFewOffers();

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
  views: FieldView[];
  changed: () => void;
  focus: (key: string | null) => void;
  /** Marks every step asked as seen, before an answer is changed from the check. */
  change: () => void;
  /** The next step a changed answer newly asks, which is then seen. */
  followUp: () => SetupStep | undefined;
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
  const [seen, setSeen] = useState<string[] | null>(null);
  const { views, asked } = useMemo(
    () => ({
      views: answers.view(focused ?? undefined),
      asked: answers.asked(),
    }),
    // The answers change in place; the count says when.
    [answers, focused, changes],
  );
  const answering: Answering = {
    answers,
    asked,
    views,
    changed: () => {
      keepAnswers(sessionStorage, answers.answers);
      setChanges((count) => count + 1);
    },
    focus: setFocused,
    change: () => {
      setSeen(asked.map((each) => each.slug));
    },
    followUp: () => {
      const slug = seen && answers.followUp(seen);
      if (!slug) return undefined;
      setSeen([...seen, slug]);
      return asked.find((each) => each.slug === slug);
    },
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
    return (
      <Navigate to="/new/$step" params={{ step: asked[0]?.slug ?? CHECK }} />
    );
  }
  return <Step step={shown} answering={answering} />;
}

/** A field as `step` asks it: a few offers as cards, else the form's own control. */
function Asked({
  view,
  step,
  answering,
}: {
  view: FieldView;
  step: SetupStep;
  answering: Answering;
}) {
  const props = {
    view,
    editor: answering.answers,
    changed: answering.changed,
    focus: answering.focus,
  };
  const isFew = view.control === "choice" && view.offers.length <= FEW_OFFERS;
  const isPartner = step.statement === true;
  return (
    <>
      {isFew ? <Choices {...props} /> : <Field {...props} />}
      {step.statement !== null &&
        view.control === "choice" &&
        view.text === STATEMENT && (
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
  const { answers, views } = answering;
  const { place, count, before, after } = answers.around(step.slug) ?? {
    place: 0,
    count: 0,
  };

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
          const followUp =
            field === undefined ? undefined : answering.followUp();
          if (followUp) {
            void navigate({
              to: "/new/$step",
              params: { step: followUp.slug },
              search: { field: followUp.keys[0] },
            });
            return;
          }
          const next = field === undefined ? after : CHECK;
          void navigate({ to: "/new/$step", params: { step: next ?? CHECK } });
        }}
      >
        {views
          .filter((view) => step.keys.includes(view.key))
          .map((view) => (
            <Asked
              key={fieldId(view)}
              view={view}
              step={step}
              answering={answering}
            />
          ))}
        <div className="flex flex-wrap gap-2 pt-2">
          <Button type="submit">Continue</Button>
          <Button variant="outline" asChild>
            <Link to="/new/$step" params={{ step: before ?? WELCOME }}>
              Back
            </Link>
          </Button>
          <Button type="button" variant="ghost" onClick={answering.leave}>
            Cancel
          </Button>
        </div>
      </form>
    </section>
  );
}
