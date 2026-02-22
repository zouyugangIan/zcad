import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

test("selection stress replay fixture is available for e2e pipeline", async ({ page }) => {
  const fixture = JSON.parse(
    readFileSync("tests/replay/selection_stress_replay_2026.json", "utf-8")
  ) as {
    schema_version: string;
    steps: unknown[];
  };

  expect(fixture.schema_version).toBe("selection_replay.v1");
  expect(fixture.steps.length).toBeGreaterThan(8);

  await page.goto("/");
  const frame = page.frameLocator('[data-testid="legacy-ui-frame"]');
  await expect(frame.locator("#cad-canvas")).toBeVisible();
});
