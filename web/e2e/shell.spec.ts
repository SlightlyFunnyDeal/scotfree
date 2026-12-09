import {
  example,
  expect,
  expectAccessible,
  isPhone,
  PHONE,
  searchesDone,
  seed,
  test,
} from "./support";

const REPO = "https://github.com/SlightlyFunnyDeal/scotfree";

test("the sidebar says how many items each of the plan's pages holds", async ({
  page,
}) => {
  await seed(
    page,
    { "/starter.toml": example("starter.toml") },
    "/starter.toml",
    "#/plan/accounts",
  );
  const nav = page.getByRole("navigation", { name: "Main" });
  const accounts = nav.getByRole("link", { name: /^Accounts/ });
  await expect(page.locator("tbody tr").first()).toBeVisible();
  const held = await page.locator("tbody tr").count();
  expect(held).toBeGreaterThan(1);
  await expect(accounts).toHaveText(`Accounts${held}`);
  await expect(nav.getByRole("link", { name: /^Settings/ })).toHaveText(
    "Settings",
  );
  await expectAccessible(page);

  await page.getByRole("button", { name: "Delete" }).click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: "Delete" })
    .click();
  await expect(accounts).toHaveText(`Accounts${held - 1}`);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(accounts).toHaveText(`Accounts${held}`);

  await page.goto("#/tools/roth-conversions");
  const tools = nav.getByRole("link", { name: /^SSA Benefits/ });
  await expect(tools).toHaveText("SSA Benefits");
});

test(
  "a group's tab comes back to the page last shown in it",
  PHONE,
  async ({ page }, testInfo) => {
    await seed(
      page,
      { "/starter.toml": example("starter.toml") },
      "/starter.toml",
      "#/tools/historical",
    );
    const nav = page.getByRole("navigation", { name: "Main" });
    const tab = (name: string) => nav.getByRole("link", { name, exact: true });
    await expect(
      page.getByRole("heading", { name: "Historical", level: 1 }),
    ).toBeVisible();
    await tab("Tools").click();
    await expect(page, "an open group's own tab stays").toHaveURL(
      /#\/tools\/historical/,
    );
    await tab("Plan").click();
    await page.waitForURL(/#\/plan\/accounts/);
    await tab("Tools").click();
    await page.waitForURL(/#\/tools\/historical/);

    await page.goto("#/plan/expenses");
    await expect(
      page.getByRole("heading", { name: "Expenses", level: 1 }),
    ).toBeVisible();
    await tab("Ledger").click();
    await page.waitForURL(/#\/ledger/);
    if (isPhone(testInfo)) {
      await tab("Plan").click();
    } else {
      await page.keyboard.press("5");
    }
    await page.waitForURL(/#\/plan\/expenses/);
  },
);

test("every page the sidebar lists opens", async ({ page }) => {
  await seed(
    page,
    { "/couple.toml": example("mid-career-couple.toml") },
    "/couple.toml",
  );
  // The sidebar lists a group's pages while the group is open.
  const hashes = new Set<string>();
  for (const group of ["#/tools/roth-conversions", "#/plan/accounts"]) {
    await page.goto(group);
    const links = page
      .getByRole("navigation", { name: "Main" })
      .getByRole("link");
    await expect(links.first()).toBeVisible();
    for (const href of await links.evaluateAll((each) =>
      each.map((link) => link.getAttribute("href") ?? ""),
    ))
      hashes.add(href);
  }
  expect(hashes.size, "the sidebar lists every page").toBeGreaterThan(15);
  for (const hash of hashes) {
    await page.goto(hash.startsWith("#") ? hash : `#${hash}`);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  }
});

test(
  "the app says what it is, and every page ends in the ways out of it",
  PHONE,
  async ({ page }, testInfo) => {
    await page.goto("./");
    await expect(
      page.getByText(/^ScotFree projects a household's finances/),
    ).toBeVisible();

    const footer = page.getByRole("contentinfo");
    await expect(footer).toContainText("doesn't give financial advice");
    await expect(footer).toContainText(/Version \d+\.\d+\.\d+/);
    await expect(
      footer.getByRole("link", { name: "Source on GitHub" }),
    ).toHaveAttribute("href", REPO);
    const report = await footer
      .getByRole("link", { name: "Report an issue" })
      .getAttribute("href");
    const [address, body] = (report ?? "").split("?body=");
    expect(address).toBe(`${REPO}/issues/new`);
    expect(decodeURIComponent(body ?? "")).toMatch(
      /\nScotFree \d+\.\d+\.\d+, the web app\nMozilla\/.+$/,
    );

    const mark = page.getByRole("link", { name: "ScotFree on GitHub" });
    if (isPhone(testInfo)) {
      await expect(mark).toBeHidden();
    } else {
      await expect(mark).toHaveAttribute("href", REPO);
      await expect(mark).toHaveAttribute("target", "_blank");
    }

    await page.getByRole("button", { name: /^Starter/ }).click();
    await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
    await expect(footer).toContainText("doesn't give financial advice");
  },
);

test("number keys reach the tabs, outside a dialog or a field, and the skip link the page", async ({
  page,
}) => {
  await seed(
    page,
    { "/couple.toml": example("retired-couple.toml") },
    "/couple.toml",
  );
  await expect(
    page.getByRole("heading", { name: "Overview", level: 1 }),
  ).toBeVisible();
  await page.keyboard.press("2");
  await page.waitForURL(/#\/ledger/);
  await page.keyboard.press("5");
  await page.waitForURL(/#\/plan\/accounts/);
  await page.keyboard.press("?");
  await expect(
    page.getByRole("dialog", { name: "Keyboard shortcuts" }),
  ).toBeVisible();
  await expectAccessible(page);
  await page.keyboard.press("3");
  expect(page.url()).toMatch(/#\/plan\/accounts/);
  await page.keyboard.press("Escape");
  await page.goto("#/tools/tax-tables");
  await page.getByLabel("State").focus();
  await page.keyboard.press("1");
  expect(page.url()).toMatch(/tax-tables/);

  await page.goto("#/overview");
  await searchesDone(page);
  await page.reload();
  await expect(
    page.getByRole("heading", { name: "Overview", level: 1 }),
  ).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(
    page.getByRole("link", { name: "Skip to the page" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator("main")).toBeFocused();
});
