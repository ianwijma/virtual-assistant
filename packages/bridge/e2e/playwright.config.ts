import { defineConfig } from "@playwright/test";
import { PAGE_ORIGIN } from "./page-address";

// Run with `just e2e-saved-copy`, which builds the core and the page first.
export default defineConfig({
  testMatch: "*.e2e.ts",
  outputDir: "../../../target/e2e-saved-copy",
  reporter: "list",
  timeout: 60_000,
  expect: { timeout: 20_000 },
  webServer: {
    command: "bun run e2e:serve",
    cwd: "..",
    url: PAGE_ORIGIN,
  },
});
