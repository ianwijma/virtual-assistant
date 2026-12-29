// What a browser offers the shared screens. What it lacks is left out, and the
// screens leave out what needs it.
import type { AppPlatform } from "@heem/app-frame/platform";
import { capabilities } from "./capabilities";
import { openPage } from "./openPage";

const loadAnew = () => window.location.reload();

/** A browser can always load its page anew. */
export type BrowserPlatform = AppPlatform & { loadAnew(): void };

export const browserPlatform: BrowserPlatform = {
  isPhoneApp: false,
  registrationForm: () => "web_app",
  capabilities: async () => capabilities,
  // The core confirms a notification itself, once it is stored.
  appSendsReceipts: true,
  hasOwnServer: true,
  loadAnew,
  openPage,
  openCardPage: openPage,
  // `WebApp` makes the real one for each core, since a reset depends on what
  // home answered there. No shared screen asks for this one yet.
  reset: {
    begin: async () => {
      throw new Error("the web app is reset through its core");
    },
    restart: async () => loadAnew(),
  },
};
