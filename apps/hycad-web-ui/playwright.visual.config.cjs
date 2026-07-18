const { defineConfig, devices } = require("@playwright/test");
const { existsSync } = require("node:fs");

const configuredExecutable = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH;
const systemChrome = "/usr/bin/google-chrome";
const executablePath = configuredExecutable ||
  (existsSync(systemChrome) ? systemChrome : undefined);

module.exports = defineConfig({
  testDir: "./tests/visual",
  testMatch: "**/*.spec.ts",
  timeout: 60_000,
  retries: 0,
  expect: {
    toHaveScreenshot: {
      maxDiffPixelRatio: 0.01,
    },
  },
  use: {
    baseURL: "http://127.0.0.1:3000",
    trace: "retain-on-failure",
  },
  webServer: {
    // test:visual builds the current WASM before Playwright starts the server.
    command: "bun run dev:prepared",
    url: "http://127.0.0.1:3000",
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: executablePath ? { executablePath } : {},
      },
    },
  ],
});
