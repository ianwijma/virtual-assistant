import { defineConfig } from "@playwright/test";

// Run with `just e2e`, which builds the server and the panel first.
export default defineConfig({
  testDir: "../..",
  testMatch: "**/e2e/*.e2e.ts",
  outputDir: "../../../../../../target/e2e",
  reporter: "list",
  timeout: 180_000,
  expect: { timeout: 20_000 },
  use: {
    actionTimeout: 20_000,
    trace: "retain-on-failure",
    // The server signs its own certificate. The flag covers the core's
    // worker, which opens the connection.
    ignoreHTTPSErrors: true,
    launchOptions: { args: ["--ignore-certificate-errors"] },
    viewport: { width: 1280, height: 800 },
  },
});
