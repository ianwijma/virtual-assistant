import { defineConfig } from "@playwright/test";

const ORIGIN = "http://localhost:5196";

// Run with `just measure-figure`, which builds the web app first.
export default defineConfig({
  testMatch: "*.measure.ts",
  outputDir: "../../../../target/measure-figure",
  reporter: [["list"], ["./figure-table.ts"]],
  workers: 1,
  // Two half minutes on a slowed-down processor, and the loading.
  timeout: 240_000,
  use: {
    baseURL: ORIGIN,
    browserName: "chromium",
    viewport: { width: 1280, height: 800 },
    // The runner has no graphics card. Chromium then draws in software, and only
    // when it is told that this is fine.
    launchOptions: { args: ["--enable-unsafe-swiftshader"] },
  },
  webServer: {
    command:
      "bunx vite preview --host localhost --port 5196 --strictPort --outDir dist",
    cwd: "../../../../apps/web-voice",
    url: `${ORIGIN}/app/`,
  },
});
