import { readFileSync } from "node:fs";

import AxeBuilder from "@axe-core/playwright";
import {
  test as base,
  expect,
  type Locator,
  type Page,
  type TestInfo,
} from "@playwright/test";

/** The WCAG levels every page is held to. */
const WCAG = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];

const EXAMPLES = new URL("../../examples/", import.meta.url);

const MONTE_CARLO = "[market.monte_carlo]";

/** The table every seeded plan states: a tenth of the markets a plan runs through unasked. */
const FEW_MARKETS = `${MONTE_CARLO}\ntrials = 100`;

/** An example plan's text as the client ships it, but for how many random markets it runs through. */
export function example(file: string): string {
  const text = readFileSync(new URL(file, EXAMPLES), "utf8");
  return text.includes(MONTE_CARLO)
    ? text.replace(MONTE_CARLO, FEW_MARKETS)
    : `${text}\n${FEW_MARKETS}\n`;
}

/** A Social Security statement as ssa.gov gives one. */
export const STATEMENT = new URL(
  "../../tests/fixtures/statement.xml",
  import.meta.url,
).pathname;

/**
 * Opens the app at `hash` over a workspace of `files`, `last` the document
 * open: written before the page's first script runs, once for the context,
 * so that a reload or a second tab finds what the test left.
 */
export async function seed(
  page: Page,
  files: Record<string, string>,
  last: string | null,
  hash = "#/overview",
) {
  await page.context().addInitScript(
    ([files, last]) => {
      const SEEDED = "e2e:seeded";
      if (localStorage.getItem(SEEDED) !== null) return;
      localStorage.setItem(SEEDED, "");
      for (const [path, text] of Object.entries(files)) {
        localStorage.setItem(`scotfree-app:file:${path}`, text);
      }
      if (last) localStorage.setItem("scotfree-app:last", last);
    },
    [files, last] as const,
  );
  await page.goto(hash);
}

/** How long a search in a worker may take, on the slowest runner. */
export const SEARCH = { timeout: 110_000 };

/** A sum written in full, its thousands separated: `$1,392,004`. */
export const FULL_MONEY = /\$\d{1,3}(,\d{3})+/;
/** A difference written in full: `+$1,392,004`. */
export const SIGNED_MONEY = new RegExp(`[+-]${FULL_MONEY.source}`);
/** A sum written compact: `$42k`, `$4.44M`. */
export const COMPACT_MONEY = /\$\d+(\.\d+)?[kM]\b/;

/** Tags a test a phone can break: the phone projects run these alone. */
export const PHONE = { tag: "@phone" };

/**
 * Tags a test that waits on a tool's search: Chromium alone runs these, the
 * answer being the WebAssembly engine's, the same in every browser.
 */
export const SEARCHED = { tag: "@search" };

export function isPhone(testInfo: TestInfo): boolean {
  return testInfo.project.name.endsWith("-phone");
}

/** A row by what its name begins with: a table's, or on a phone its list's button. */
export function rowNamed(
  within: Page | Locator,
  testInfo: TestInfo,
  name: string,
): Locator {
  const named = new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`);
  return isPhone(testInfo)
    ? within.getByRole("button", { name: named })
    : within.getByRole("row", { name: named });
}

/** Scrolls the window down, short of the page's end, and gives where it came to. */
export async function scrollDown(page: Page): Promise<number> {
  const top = await page.evaluate(() => {
    const end = document.documentElement.scrollHeight - window.innerHeight;
    window.scrollTo(0, Math.min(300, end / 2));
    return window.scrollY;
  });
  expect(top, "the page is long enough to scroll").toBeGreaterThan(0);
  return top;
}

/** The pages the navigation named `nav` leads to, opened at `first`. */
export async function pagesOf(
  page: Page,
  nav: string,
  first: string,
): Promise<string[]> {
  await page.goto(first);
  const links = page.getByRole("navigation", { name: nav }).getByRole("link");
  await expect(links.first()).toBeVisible();
  return links.evaluateAll((each) =>
    each.map((link) => link.getAttribute("href") ?? ""),
  );
}

/** Every search on the page has answered. */
export async function searchesDone(page: Page) {
  await expect(page.getByText("Searching…")).toHaveCount(0, SEARCH);
}

/** Opens the workspace's `name` from the File menu. */
export async function openPlan(page: Page, name: string) {
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Open" }).click();
  await page.getByRole("menuitem", { name }).click();
}

/** Opens Manage plans from the File menu, once the menu has gone. */
export async function managePlans(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Manage plans…" }).click();
  await expect(page.locator("[data-slot=dropdown-menu-content]")).toHaveCount(
    0,
  );
  return page.getByRole("dialog", { name: "Manage plans" });
}

/** Ticks the workspace's `name` in among the plans compared. */
export async function compareWith(page: Page, name: string) {
  await page.getByRole("button", { name: "Compare with" }).click();
  await page.getByRole("menuitemcheckbox", { name }).click();
  await page.keyboard.press("Escape");
  await page.waitForURL(/with=/);
}

/** Leaving a form at `address`, over `base`, with `field` edited asks first, and discards. */
export async function expectLeavingAsks(
  page: Page,
  base: string,
  address: string,
  field: string,
) {
  await page.goto(base);
  await page.getByRole("heading", { level: 1 }).waitFor();
  await page.goto(address);
  const sheet = page.getByRole("dialog");
  await sheet.getByLabel(field, { exact: true }).fill("7");
  await expectAccessible(page);
  await page.goBack();
  await expect(
    page.getByRole("alertdialog").getByText("Apply your edits first?"),
  ).toBeVisible();
  await page.getByRole("button", { name: "Discard edits" }).click();
  await expect(sheet).toHaveCount(0);
}

/** The one engine axe runs in: it reads the DOM and computed styles, which the engines agree on. */
const AXE_ENGINE = "chromium";

/** The page as it stands breaks no WCAG A or AA rule axe can check, asked in Chromium alone. */
export async function expectAccessible(page: Page) {
  if (page.context().browser()?.browserType().name() !== AXE_ENGINE) return;
  const { violations } = await new AxeBuilder({ page })
    .withTags(WCAG)
    .analyze();
  const said = violations.map(
    (violation) =>
      `${violation.id}: ${violation.nodes.map((node) => node.target.join(" ")).join(", ")}`,
  );
  expect(said).toEqual([]);
}

/** Playwright's driver inside Firefox, which logs a worker's load cut short by a navigation as the page's. */
const DRIVER = "chrome://juggler/";

/** Every test, failing on anything the page throws or logs as an error. */
export const test = base.extend<{ pageErrors: undefined }>({
  pageErrors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => {
        if (message.type() !== "error" || message.text().includes(DRIVER))
          return;
        errors.push(message.text());
      });
      await use(undefined);
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };
