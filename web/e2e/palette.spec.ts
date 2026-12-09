import { example, expect, expectAccessible, seed, test } from "./support";

test("the palette finds pages, plans and actions", async ({ page }) => {
  await seed(
    page,
    {
      "/early.toml": example("early-retiree.toml"),
      "/couple.toml": example("retired-couple.toml"),
    },
    "/early.toml",
    "#/overview?year=2030",
  );
  await expect(
    page.getByRole("heading", { name: "Overview", level: 1 }),
  ).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  const find = page.getByRole("combobox", {
    name: "Find a page, a plan or an action",
  });
  await find.fill("roth conv");
  await expect(page.getByRole("option").first()).toHaveText(
    "Tools · Roth ConversionsPage",
  );
  await expectAccessible(page);
  await page.keyboard.press("Enter");
  await page.waitForURL(/#\/tools\/roth-conversions\?.*year=2030/);
  await expect(
    page.getByRole("heading", { name: "Roth Conversions", level: 1 }),
  ).toBeFocused();

  await page
    .getByRole("button", { name: "Find a page, a plan or an action" })
    .click();
  await find.fill("open");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await expect(page.getByRole("option", { selected: true })).toHaveText(
    "Open couple.tomlPlan",
  );
  await page.keyboard.press("Enter");
  await expect(page.locator("header").getByText("couple.toml")).toBeVisible();
});
