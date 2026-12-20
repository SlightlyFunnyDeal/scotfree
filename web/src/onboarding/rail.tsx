import { setupCheck } from "@wasm/scotfree.js";

import { cn } from "@/lib/utils";
import type { Answering } from "@/onboarding/page";

/** The check's section, which follows every section asked. */
const REVIEW = setupCheck().section;

/** The sections asked, the one `current` marked. */
export function SectionRail({
  answering,
  current,
}: {
  answering: Answering;
  current: string;
}) {
  const sections = [...answering.answers.sections(), REVIEW];
  return (
    <nav aria-label="New plan sections">
      <ol className="flex flex-wrap gap-x-4 gap-y-1 text-sm">
        {sections.map((section) => (
          <li
            key={section}
            aria-current={section === current ? "step" : undefined}
            className={cn(
              section === current
                ? "text-foreground font-semibold"
                : "text-muted-foreground",
            )}
          >
            {section}
          </li>
        ))}
      </ol>
    </nav>
  );
}
