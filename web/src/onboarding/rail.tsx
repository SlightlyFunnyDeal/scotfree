import { cn } from "@/lib/utils";
import type { Answering } from "@/onboarding/page";
import { CHECK, sectionsOf, WELCOME } from "@/onboarding/steps";

/** The sections asked, the one `current` marked. */
export function SectionRail({
  answering,
  current,
}: {
  answering: Answering;
  current: string;
}) {
  const { asked, steps } = answering;
  const sections = sectionsOf([
    ...asked.filter((each) => each.slug !== WELCOME),
    ...steps.filter((each) => each.slug === CHECK),
  ]);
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
