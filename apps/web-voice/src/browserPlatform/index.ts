// What a browser offers the shared screens. What it lacks is left out, and the
// screens leave out what needs it.
import type { AppPlatform, ResetApi } from "@heem/app-frame/platform";
import { capabilities } from "./capabilities";
import { openPage } from "./openPage";

const loadAnew = () => window.location.reload();

/** A browser can always load its page anew. */
export type BrowserPlatform = AppPlatform & { loadAnew(): void };

export const browserPlatform: BrowserPlatform = {
  isPhoneApp: false,
  // Not yet: the page has no microphone and no sound.
  canTalk: false,
  // It is only a name so far.
  leftOutAreas: ["clipboard"],
  registrationForm: () => "web_app",
  capabilities: async () => capabilities,
  // The core confirms a notification itself, once it is stored.
  appSendsReceipts: true,
  hasOwnServer: true,
  loadAnew,
  openPage,
  openCardPage: openPage,
  // Only the frame resets, and that has the one of its core.
  reset: {
    begin: async () => {
      throw new Error("the web app is reset through its core");
    },
    restart: async () => loadAnew(),
  },
};

/**
 * The platform of the frame on one core. A reset depends on what home answered
 * there. It cannot load the page anew: `followSignIn` does that, once the browser
 * has stored that home removed it.
 */
export const platformOfFrame = (
  { loadAnew: _, ...platform }: BrowserPlatform,
  reset: ResetApi,
): AppPlatform => ({ ...platform, reset });
