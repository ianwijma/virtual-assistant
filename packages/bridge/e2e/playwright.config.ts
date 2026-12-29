import { defineConfig } from "@playwright/test";
import { PAGE_ORIGIN } from "./page-address";

// Run with `just e2e-saved-copy`, which builds the core, the server and the
// page first.
export default defineConfig({
  testMatch: "*.e2e.ts",
  outputDir: "../../../target/e2e-saved-copy",
  reporter: "list",
  // One page address leads to one server: a test that wants none would meet the
  // one of another test.
  workers: 1,
  timeout: 60_000,
  expect: { timeout: 20_000 },
  webServer: {
    command: "bun run e2e:serve",
    cwd: "..",
    url: PAGE_ORIGIN,
    ignoreHTTPSErrors: true,
  },
});
