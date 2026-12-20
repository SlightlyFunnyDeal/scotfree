import { Link } from "@tanstack/react-router";
import type { FieldView } from "@wasm/scotfree.js";
import { useMemo, useState } from "react";

import { MarginNote } from "@/components/margin-note";
import { Button } from "@/components/ui/button";
import { useFileActions } from "@/files/actions";
import { cn, INPUT, messageOf } from "@/lib/utils";
import type { Answering } from "@/onboarding/page";
import { SectionRail } from "@/onboarding/rail";
import { CHECK, sectionsOf, WELCOME } from "@/onboarding/steps";
import { planName } from "@/workspace";

/** What a field holds, as its control shows it, or what its blank stands for. */
function answerOf(view: FieldView): string {
  const offer = view.offers.find((each) => each.value === view.text);
  return offer?.label ?? (view.text || view.unstated);
}

/** Every answer read back by section, each to be changed, then the plan named and made. */
export function CheckAnswers({ answering }: { answering: Answering }) {
  const { answers, views } = answering;
  const asked = answering.asked.filter((step) => step.slug !== WELCOME);
  const check = answering.steps.find((step) => step.slug === CHECK);
  const stepOf = (key: string) =>
    asked.find((step) => step.keys.includes(key))?.slug ?? WELCOME;
  const actions = useFileActions();
  const made = useMemo(() => {
    try {
      return { plan: answers.create(), problem: null };
    } catch (thrown) {
      return { plan: null, problem: messageOf(thrown) };
    }
  }, [answers]);
  const [name, setName] = useState(made.plan?.name ?? "");

  return (
    <section className="max-w-prose space-y-8">
      <SectionRail answering={answering} current={check?.section ?? ""} />
      <div className="space-y-2">
        <h1 className="text-2xl font-semibold tracking-tight">
          {check?.title}
        </h1>
        <p className="text-muted-foreground">{check?.lead}</p>
      </div>
      {sectionsOf(asked).map((section) => (
        <div key={section} className="space-y-2">
          <h2 className="font-semibold">{section}</h2>
          <dl className="bg-card divide-y rounded-md border text-sm">
            {asked
              .filter((step) => step.section === section)
              .flatMap((step) => step.keys)
              .map((key) => views.find((view) => view.key === key))
              .filter((view) => view !== undefined)
              .map((view) => (
                <div
                  key={view.key}
                  className="grid grid-cols-[minmax(8rem,min(40%,14rem))_1fr_auto] items-baseline gap-3 px-4 py-2"
                >
                  <dt className="text-muted-foreground">{view.label}</dt>
                  <dd
                    className={cn(
                      "break-words",
                      view.text === "" && "text-muted-foreground",
                    )}
                  >
                    {answerOf(view)}
                  </dd>
                  <dd>
                    <Link
                      to="/new/$step"
                      params={{ step: stepOf(view.key) }}
                      search={{ field: view.key }}
                      className="underline underline-offset-4"
                    >
                      Change<span className="sr-only"> {view.label}</span>
                    </Link>
                  </dd>
                </div>
              ))}
          </dl>
        </div>
      ))}
      {made.problem !== null ? (
        <MarginNote zone="shortfall" role="alert">
          <p className="text-sm">{made.problem}</p>
        </MarginNote>
      ) : (
        <form
          className="space-y-3"
          onSubmit={(event) => {
            event.preventDefault();
            if (!name.trim()) return;
            actions.add(planName(name), made.plan.text, answering.finish);
          }}
        >
          <div className="grid gap-1.5">
            <label htmlFor="new-plan-name" className="text-sm font-medium">
              File name
            </label>
            <input
              id="new-plan-name"
              className={INPUT}
              value={name}
              required
              onChange={(event) => {
                setName(event.target.value);
              }}
            />
          </div>
          <div className="flex flex-wrap gap-2">
            <Button type="submit">Create plan</Button>
            <Button type="button" variant="ghost" onClick={answering.leave}>
              Cancel
            </Button>
          </div>
        </form>
      )}
    </section>
  );
}
