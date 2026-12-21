import type { Page } from "@playwright/test";

import { expect, expectAccessible, STATEMENT, test } from "./support";

const ANSWERS = "scotfree-app:new-plan";

async function next(page: Page, step: string) {
  await page.getByRole("button", { name: "Continue" }).click();
  await page.waitForURL(new RegExp(`#/new/${step}`));
}

function kept(page: Page) {
  return page.evaluate((key) => sessionStorage.getItem(key), ANSWERS);
}

test("a first visit is welcomed, then a plan is made a question at a time", async ({
  page,
}) => {
  await page.goto("./");
  await expect(
    page.getByRole("heading", { name: "Welcome to ScotFree" }),
  ).toBeVisible();
  await expect(page.getByText("Yours alone")).toBeVisible();
  await expectAccessible(page);
  await page.getByRole("link", { name: "Answer a few questions" }).click();
  await page.waitForURL(/#\/new\/household/);
  await expect(
    page.getByRole("heading", { name: "Who is this plan for?" }),
  ).toBeVisible();
  const rail = page.getByRole("navigation", { name: "New plan sections" });
  await expect(rail.getByText("Basics")).toHaveAttribute(
    "aria-current",
    "step",
  );
  await expectAccessible(page);
  await page.getByLabel("Single").check();
  await next(page, "stage");
  await page.getByLabel("Working").check();
  await next(page, "name");
  await page.getByLabel("Your name").fill("Jordan");
  await next(page, "birth");
  await page.getByLabel("Birth year or date").fill("1975");
  await page.getByLabel("Birth year or date").blur();
  await page.reload();
  await expect(page.getByLabel("Birth year or date")).toHaveValue("1975");
  await next(page, "state");
  await page.getByLabel("State").selectOption({ label: "Oregon" });
  await next(page, "accounts");
  await page.getByLabel("401(k), 403(b) or 457(b)").check();
  await next(page, "workplace");
  await page.getByLabel("Your workplace plan").fill("120000");
  await next(page, "saving");
  await next(page, "match");
  await next(page, "retirement");
  await expect(page.getByLabel("Retirement age")).toHaveAttribute(
    "placeholder",
    "Blank is 65",
  );
  await next(page, "salary");
  await page.getByLabel("Salary").fill("90000");
  await next(page, "pension");
  await next(page, "benefit");
  await expect(page.getByText("Download your Statement Data")).toBeVisible();
  await page.getByLabel("Your statement, uploaded").check();
  await page
    .locator('input[type=file][accept=".xml"]')
    .setInputFiles(STATEMENT);
  await expect(page.getByRole("status")).toHaveText(
    /^recorded 3 years of earnings for Jordan/,
  );
  await expectAccessible(page);
  await next(page, "claim");
  await next(page, "spending");
  await page.getByLabel("Spending", { exact: true }).fill("60000");
  await next(page, "check");

  await expect(
    page.getByRole("heading", { name: "Check your answers" }),
  ).toBeVisible();
  await expect(page.getByRole("heading", { name: "Accounts" })).toBeVisible();
  await expect(page.getByText("1975-06-14", { exact: true })).toBeVisible();
  await expect(page.getByText("65, the default", { exact: true })).toHaveClass(
    /text-muted-foreground/,
  );
  await expectAccessible(page);

  await page.getByRole("link", { name: "Change Filing status" }).click();
  await page.waitForURL(/#\/new\/household\?.*field=filing/);
  await page.getByLabel("Married filing jointly").check();
  await next(page, "partner-name");
  await page.getByLabel("Partner's name").fill("Alex");
  for (const step of [
    "partner-birth",
    "partner-retirement",
    "partner-salary",
    "partner-pension",
    "partner-benefit",
    "partner-claim",
    "check",
  ]) {
    await next(page, step);
  }
  await page.getByRole("link", { name: "Change Partner's name" }).click();
  await next(page, "check");
  await expect(page.getByText("Alex", { exact: true })).toBeVisible();

  await expect(page.getByLabel("File name")).toHaveValue("Jordan");
  await page.getByRole("button", { name: "Create plan" }).click();
  await page.waitForURL(/#\/new\/finish/);
  await expect(
    page.getByRole("heading", { name: "Your plan is made" }),
  ).toBeVisible();
  await expect(page.getByText("Money lasts")).toBeVisible();
  await expect(page.locator("header").getByText("Jordan.toml")).toBeVisible();
  expect(await kept(page)).toBeNull();
  await expectAccessible(page);
  await page.getByRole("link", { name: "Go to the Overview" }).click();
  await page.waitForURL(/#\/overview/);
});

test("a second plan keeps the first, and Cancel and unsaved edits are minded", async ({
  page,
}) => {
  await page.goto("./");
  await page.getByRole("link", { name: "Answer a few questions" }).click();
  await page.waitForURL(/#\/new\/household/);
  await page.goto("#/new/name");
  await page.getByLabel("Your name").fill("Jordan");
  await page.goto("#/new/check");
  await page.getByRole("button", { name: "Create plan" }).click();
  await page.waitForURL(/#\/new\/finish/);

  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New plan…" }).click();
  await page.waitForURL(/#\/new\/household/);
  await next(page, "stage");
  await page.goto("#/new/name");
  await expect(page.getByLabel("Your name")).toHaveValue("");
  await page.getByLabel("Your name").fill("Jordan");
  await page.goto("#/new/check");
  await page.getByRole("button", { name: "Create plan" }).click();
  await expect(
    page.getByRole("alertdialog").getByText("Replace Jordan.toml?"),
  ).toBeVisible();
  await page.getByRole("button", { name: "Keep the one I have" }).click();
  await expect(
    page.getByRole("heading", { name: "Check your answers" }),
  ).toBeVisible();
  await page.getByLabel("File name").fill("Second");
  await page.getByRole("button", { name: "Create plan" }).click();
  await page.waitForURL(/#\/new\/finish/);
  await expect(page.locator("header").getByText("Second.toml")).toBeVisible();

  await page.goto("#/new/name");
  await page.getByLabel("Your name").fill("Temp");
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.waitForURL(/#\/overview/);
  expect(await kept(page)).toBeNull();

  await page.goto("#/plan/people?edit=0");
  await page.getByLabel("Name", { exact: true }).fill("Renamed");
  await page.getByRole("button", { name: "Apply" }).click();
  await page.goto("#/new/check");
  await page.getByLabel("File name").fill("Third");
  await page.getByRole("button", { name: "Create plan" }).click();
  await expect(page.getByText("Save your edits first?")).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).last().click();
  expect(page.url()).toMatch(/#\/new\/check/);
});
