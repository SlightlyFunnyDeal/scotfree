import { setupFeatures, setupSteps } from "@wasm/scotfree.js";
import { useMemo } from "react";

import { WaysToStart } from "@/files/start";
import { WELCOME } from "@/onboarding/steps";

/** What ScotFree does, as the client says it, then the ways to start a plan. */
export function Welcome() {
  const { step, features } = useMemo(
    () => ({
      step: setupSteps().find((each) => each.slug === WELCOME),
      features: setupFeatures(),
    }),
    [],
  );
  return (
    <section className="max-w-prose space-y-8">
      <div className="space-y-2">
        <h1 className="text-2xl font-semibold tracking-tight">{step?.title}</h1>
        <p className="text-muted-foreground">{step?.lead}</p>
      </div>
      <dl className="grid gap-4 sm:grid-cols-2">
        {features.map(([heading, line]) => (
          <div
            key={heading}
            className="bg-card space-y-1 rounded-md border p-4"
          >
            <dt className="font-semibold">{heading}</dt>
            <dd className="text-muted-foreground text-sm">{line}</dd>
          </div>
        ))}
      </dl>
      <div className="space-y-6">
        <h2 className="text-xl font-semibold tracking-tight">
          Start with a plan
        </h2>
        <WaysToStart />
      </div>
    </section>
  );
}
