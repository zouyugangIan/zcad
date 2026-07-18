const { defineConfig, devices } = require("@playwright/test");
const { existsSync } = require("node:fs");

const configuredExecutable = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH;
const systemChrome = "/usr/bin/google-chrome";
const executablePath = configuredExecutable ||
  (existsSync(systemChrome) ? systemChrome : undefined);
const browserLaunchOptions = executablePath ? { executablePath } : {};
const gpuLaunchArgs = process.env.CI
  ? [
      "--enable-unsafe-webgpu",
      "--use-angle=vulkan",
      "--enable-features=Vulkan",
      "--disable-vulkan-surface",
    ]
  : ["--enable-unsafe-webgpu"];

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
        // Chrome 150's Linux headless software adapter destroys all WebGPU
        // devices on first submit. Local GPU regressions therefore use the
        // real display; CI uses Chromium's documented Vulkan headless path.
        headless: Boolean(process.env.CI),
        launchOptions: {
          ...browserLaunchOptions,
          args: gpuLaunchArgs,
        },
      },
    },
  ],
});
