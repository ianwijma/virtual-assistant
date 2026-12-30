import { defineConfig } from "@playwright/test";
import { PAGE_ORIGIN } from "./page-address";

// Run with `just e2e-saved-copy`, which builds the core, the server and the
// page first.
export default defineConfig({
  testMatch: "*.e2e.ts",
  outputDir: "../../../target/e2e-saved-copy",
  // With the time of each step: one browser may be much slower than the other.
  reporter: [["list", { printSteps: true }]],
  // One page address leads to one server: a test that wants none would meet the
  // one of another test.
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 20_000 },
  // Firefox ends a transaction in its own way, see indexed_db.rs of
  // heem-browser-database.
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    { name: "firefox", use: { browserName: "firefox" } },
  ],
  webServer: {
    command: "bun run e2e:serve",
    cwd: "..",
    url: PAGE_ORIGIN,
    ignoreHTTPSErrors: true,
  },
});
