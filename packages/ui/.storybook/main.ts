import type { StorybookConfig } from "@storybook/react-vite";
import tailwindcss from "@tailwindcss/vite";

const config: StorybookConfig = {
  framework: "@storybook/react-vite",
  stories: ["../src/**/*.stories.tsx"],
  addons: [],
  core: { disableTelemetry: true },
  viteFinal: (config) => {
    // Keep light-dark() as it is: the tokens need it, and the lowered form
    // is worked out once at :root, so .dark would not change it.
    config.build = { ...config.build, cssTarget: "esnext" };
    config.plugins = [...(config.plugins ?? []), tailwindcss()];
    return config;
  },
};

export default config;
