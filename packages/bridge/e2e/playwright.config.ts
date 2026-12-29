import { defineConfig } from "@playwright/test";
import { PAGE_ORIGIN } from "./page-address";

// Run with `just e2e-saved-copy`, which builds the core and the page first.
export default defineConfig({
  testMatch: "*.e2e.ts",
  outputDir: "../../../target/e2e-saved-copy",
  reporter: "list",
  timeout: 60_000,
  expect: { timeout: 20_000 },
  // One browser at a time: the tests watch the clock.
  workers: 1,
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
  },
});
