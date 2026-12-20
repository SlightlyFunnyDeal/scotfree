import { describe, expect, it } from "vitest";

import { keepAnswers, keptAnswers, newPlanSearch } from "@/onboarding/steps";

describe("the address", () => {
  it("reads only a field", () => {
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
