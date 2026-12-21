import { PREFIX } from "@/workspace";

/** The address of the welcome, which says what ScotFree does before anything is asked. */
export const WELCOME = "welcome";

/** The address of the check, which reads every answer back before the plan is made. */
export const CHECK = "check";

/** Where the questions start; a step not asked sends on to the first that is. */
export const NEW_PLAN_START = "household";

/** Where the answers are kept while the questions are asked, in the tab's storage. */
const KEPT = `${PREFIX}new-plan`;

/** What the address holds of a step besides its slug. */
export interface NewPlanSearch {
  /** The field a Change link lands on; Continue then goes back to the check. */
  field?: string;
}

export function newPlanSearch(search: Record<string, unknown>): NewPlanSearch {
  return typeof search.field === "string" ? { field: search.field } : {};
}

/** The answers kept from an earlier visit this tab, if any. */
export function keptAnswers(storage: Storage): string | null {
  try {
    return storage.getItem(KEPT);
  } catch {
    return null;
  }
}

/** Keeps `answers` for a reload; `null` forgets them. */
export function keepAnswers(storage: Storage, answers: string | null) {
  try {
    if (answers === null) storage.removeItem(KEPT);
    else storage.setItem(KEPT, answers);
  } catch {
    // The answers still stand on this page; only a reload loses them.
  }
}
