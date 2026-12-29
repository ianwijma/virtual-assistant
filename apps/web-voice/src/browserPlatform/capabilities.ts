import type { Capabilities } from "@heem/bridge";

/** What the web app can do. The core says the same each time it connects. */
export const capabilities: Capabilities = {
  screen: true,
  text_input: true,
  web_app: true,
};
