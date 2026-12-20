import { Link, Navigate } from "@tanstack/react-router";
import { useMemo } from "react";

import { Button } from "@/components/ui/button";
import {
  MONTE_CARLO,
  ROTH_CONVERSIONS,
  SPENDING_ESTIMATE,
  SSA_BENEFITS,
  TOOLS,
} from "@/nav";
import { Shortfall } from "@/overview/notes";
import { Strip } from "@/overview/strip";
import { useSession } from "@/session";

/** The tools a new plan is taken to next, in the order offered. */
const NEXT = [SPENDING_ESTIMATE, SSA_BENEFITS, ROTH_CONVERSIONS, MONTE_CARLO];

/** The plan just made: the Overview's headline, then where to go next. */
export function Finish() {
  const { reading } = useSession();
  const view = useMemo(
    () => reading.document?.overview(false) ?? null,
    [reading],
  );
  const plan = useMemo(() => reading.document?.planText() ?? null, [reading]);
  if (!reading.document) return <Navigate to="/overview" />;

  return (
    <section className="max-w-3xl space-y-8">
      <div className="space-y-2">
        <h1 className="text-2xl font-semibold tracking-tight">
          Your plan is made
        </h1>
        <p className="text-muted-foreground">
          Here is how it looks so far, in today&apos;s dollars. Every answer can
          be changed on the Plan tab.
        </p>
      </div>
      {view?.shortfall && <Shortfall shortfall={view.shortfall} />}
      {view && <Strip view={view} basis="today" plan={plan} />}
      <div className="space-y-3">
        <h2 className="font-semibold">Next</h2>
        <ul className="space-y-2">
          {NEXT.map((slug) => {
            const tool = TOOLS.find((each) => each.slug === slug);
            return (
              tool && (
                <li key={slug}>
                  <Link
                    to="/tools/$page"
                    params={{ page: slug }}
                    className="underline underline-offset-4"
                  >
                    {tool.title}
                  </Link>
                  <span className="text-muted-foreground text-sm">
                    {" "}
                    · {tool.holds}
                  </span>
                </li>
              )
            );
          })}
        </ul>
        <Button asChild>
          <Link to="/overview">Go to the Overview</Link>
        </Button>
      </div>
    </section>
  );
}
