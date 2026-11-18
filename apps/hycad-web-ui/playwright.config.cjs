const { defineConfig, devices } = require("@playwright/test");
const { existsSync } = require("node:fs");

const executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ||
  ["/usr/bin/google-chrome", "/usr/bin/microsoft-edge"].find(existsSync);
const browserLaunchOptions = executablePath ? { executablePath } : {};
const gpuLaunchArgs = ["--enable-unsafe-webgpu"];
if (process.platform === "linux") {
  gpuLaunchArgs.push("--enable-gpu", "--use-angle=vulkan", "--enable-features=Vulkan");
  // CI runners use software Vulkan. Local tests use the installed graphics driver.
  if (process.env.CI) gpuLaunchArgs.push("--use-vulkan=swiftshader");
}

module.exports = defineConfig({
  testDir: "./tests/e2e",
  testMatch: "**/*.spec.ts",
  timeout: 60_000,
  retries: process.env.CI ? 1 : 0,
  // Keep rendering probes isolated and limit browser load on local machines.
  workers: 1,
  use: {
    baseURL: "http://127.0.0.1:3000",
    headless: true,
    trace: "on-first-retry",
  },
  webServer: {
    // test:e2e builds the current WASM before Playwright starts the server.
    command: "bun run dev:prepared",
    url: "http://127.0.0.1:3000",
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
  projects: [
    {
      name: "chromium",
      testIgnore: "**/rendering-hidpi.spec.ts",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: browserLaunchOptions,
      },
    },
    {
      name: "chromium-hidpi",
      testMatch: "**/rendering-hidpi.spec.ts",
      use: {
        ...devices["Desktop Chrome"],
        deviceScaleFactor: 2,
        // Use the full Chromium compositor for GPU canvas screenshots.
        channel: executablePath ? undefined : "chromium",
        launchOptions: {
          ...browserLaunchOptions,
          args: gpuLaunchArgs,
        },
      },
    },
  ],
});
