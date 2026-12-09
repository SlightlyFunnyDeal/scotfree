import { example, expect, seed, test } from "./support";

test("an address that names no page says so", async ({ page }) => {
  await seed(
    page,
    { "/plan.toml": example("starter.toml") },
    "/plan.toml",
    "#/nowhere",
  );
  await expect(
    page.getByRole("heading", { name: "Page not found" }),
  ).toBeVisible();
  await page.goto("#/tools/nothing");
  await expect(
    page.getByText("There is no page at this address."),
  ).toBeVisible();
});
