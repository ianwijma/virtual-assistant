import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import type { StorybookConfig } from "@storybook/react-vite";
import tailwindcss from "@tailwindcss/vite";

const require = createRequire(import.meta.url);

// The licence files of the icons and the fonts, copied from the installed
// packages into a temporary folder that Storybook serves as /licences.
function licenceFolder(): string {
  const assets = dirname(require.resolve("@heem/assets/fonts.css"));
  const root = mkdtempSync(join(tmpdir(), "heem-licences-"));
  process.on("exit", () => rmSync(root, { recursive: true, force: true }));
  const out = join(root, "licences");
  mkdirSync(out);
  const packages = [
    ["@phosphor-icons/react", "phosphor-icons-react"],
    ["@fontsource-variable/inter", "fontsource-inter"],
    ["@fontsource-variable/jetbrains-mono", "fontsource-jetbrains-mono"],
  ];
  for (const [name, file] of packages) {
    copyFileSync(
      join(assets, "node_modules", name, "LICENSE"),
      join(out, `${file}-LICENSE`),
    );
  }
  return out;
}

const config: StorybookConfig = {
  framework: "@storybook/react-vite",
  stories: ["../src/**/*.stories.tsx"],
  addons: ["storybook-addon-pseudo-states"],
  core: { disableTelemetry: true },
  staticDirs: [{ from: licenceFolder(), to: "/licences" }],
  viteFinal: (config) => {
    // Keep light-dark() as it is: the tokens need it, and the lowered form
    // is worked out once at :root, so .dark would not change it.
    config.build = { ...config.build, cssTarget: "esnext" };
    config.plugins = [...(config.plugins ?? []), tailwindcss()];
    return config;
  },
};

export default config;
