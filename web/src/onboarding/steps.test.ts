import { describe, expect, it } from "vitest";

import {
  around,
  CHECK,
  keepAnswers,
  keptAnswers,
  newPlanSearch,
  sectionsOf,
  stepsAsked,
} from "@/onboarding/steps";

const STEPS = [
  { slug: "welcome", section: "Welcome", title: "", lead: "", keys: [] },
  {
    slug: "household",
    section: "Basics",
    title: "",
    lead: "",
    keys: ["filing"],
  },
  { slug: "you", section: "Basics", title: "", lead: "", keys: ["name"] },
  {
    slug: "partner",
    section: "Basics",
    title: "",
    lead: "",
    keys: ["partner_name"],
  },
  {
    slug: "spending",
    section: "Spending",
    title: "",
    lead: "",
    keys: ["spending"],
  },
  { slug: "check", section: "Review", title: "", lead: "", keys: [] },
];

describe("the steps", () => {
  it("skip a step with nothing on show and end at the check", () => {
    const asked = stepsAsked(STEPS, new Set(["filing", "name"]));
    expect(asked.map((step) => step.slug)).toEqual([
      "welcome",
      "household",
      "you",
    ]);
    expect(around(asked, "you")).toMatchObject({
      isAsked: true,
      place: 3,
      count: 4,
      before: "household",
      after: CHECK,
    });
    expect(around(asked, "welcome").before).toBeUndefined();
    expect(around(asked, CHECK).after).toBeUndefined();
    expect(around(asked, "partner").isAsked).toBe(false);
  });

  it("list each section once, in the order asked", () => {
    const asked = stepsAsked(STEPS, new Set(["filing", "name", "spending"]));
    expect(sectionsOf(asked)).toEqual(["Welcome", "Basics", "Spending"]);
  });

  it("read only a field from the address", () => {
    expect(newPlanSearch({ field: "name", other: 1 })).toEqual({
      field: "name",
    });
    expect(newPlanSearch({ field: 3 })).toEqual({});
  });
});

describe("the kept answers", () => {
  it("are read back until forgotten", () => {
    const storage = new Map<string, string>();
    const shim = {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => storage.set(key, value),
      removeItem: (key: string) => storage.delete(key),
    } as unknown as Storage;
    keepAnswers(shim, 'name = "Jordan"');
    expect(keptAnswers(shim)).toBe('name = "Jordan"');
    keepAnswers(shim, null);
    expect(keptAnswers(shim)).toBeNull();
  });
});
