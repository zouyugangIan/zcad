const { defineConfig, devices } = require("@playwright/test");

module.exports = defineConfig({
  testDir: "./tests/e2e",
  testMatch: "**/*.spec.ts",
  timeout: 60_000,
  retries: process.env.CI ? 1 : 0,
  // Headless Chromium uses a shared software GPU in CI. Serial execution keeps
  // independent WebGL presentation canvases from corrupting screenshot probes.
  workers: process.env.CI ? 1 : undefined,
  use: {
    baseURL: "http://127.0.0.1:3000",
    trace: "on-first-retry",
  },
  webServer: {
    // test:e2e builds the current WASM before Playwright starts the server.
    command: "npm run dev:prepared",
    url: "http://127.0.0.1:3000",
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
  projects: [
    {
      name: "chromium",
      testIgnore: "**/rendering-hidpi.spec.ts",
      use: { ...devices["Desktop Chrome"] },
    },
    {
      name: "chromium-hidpi",
      testMatch: "**/rendering-hidpi.spec.ts",
      use: {
        ...devices["Desktop Chrome"],
        deviceScaleFactor: 2,
      },
    },
  ],
});
