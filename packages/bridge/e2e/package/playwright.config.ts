import { defineConfig } from "@playwright/test";

// Run with `just e2e-package <tarball>`, which unpacks the server package and
// names its folder in `HEEM_PACKAGE_DIR`.
export default defineConfig({
  testMatch: "*.package.ts",
  outputDir: "../../../../target/e2e-package",
  reporter: [["list", { printSteps: true }]],
  // One port for the server and one for the stand-in for the language model.
  workers: 1,
  timeout: 300_000,
  expect: { timeout: 20_000 },
  use: { trace: "retain-on-failure" },
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    { name: "firefox", use: { browserName: "firefox" } },
  ],
});
