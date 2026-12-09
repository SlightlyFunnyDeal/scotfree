import { example, expect, expectAccessible, test } from "./support";

test("the Start page starts a plan from an example or an upload", async ({
  page,
}) => {
  await page.goto("./");
  await expect(
    page.getByRole("heading", { name: "Start with a plan" }),
  ).toBeVisible();
  await expectAccessible(page);
  await page.getByRole("button", { name: /^Starter/ }).click();
  await expect(page.locator("header").getByText("starter.toml")).toBeVisible();
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Upload a plan…" }).click();
  await page.locator('input[type=file][accept=".toml"]').setInputFiles({
    name: "early.toml",
    mimeType: "text/plain",
    buffer: Buffer.from(example("early-retiree.toml")),
  });
  await expect(page.locator("header").getByText("early.toml")).toBeVisible();
});
