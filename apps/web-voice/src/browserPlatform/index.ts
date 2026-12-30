// What a browser offers the shared screens. What it lacks is left out, and the
// screens leave out what needs it.
import type { AppPlatform, ResetApi } from "@heem/app-frame/platform";
import { capabilities } from "./capabilities";
import { openPage } from "./openPage";
import { createPageAddresses, forgetAddress } from "./pageAddresses";
import { createSystemNotifications } from "./systemNotifications";
import { createTappedNotifications } from "./tappedNotifications";

const loadAnew = () => window.location.reload();

/** A browser that never answers holds no reset up. */
const TAKE_DOWN_WAIT_MS = 1500;

const systemNotifications = createSystemNotifications();
const tapped = createTappedNotifications();

async function forgetPerson() {
  forgetAddress();
  tapped.forget();
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([
    systemNotifications.takeDownAll(),
    new Promise<void>((resolve) => {
      timer = setTimeout(resolve, TAKE_DOWN_WAIT_MS);
    }),
  ]);
  clearTimeout(timer);
}

export type BrowserPlatform = AppPlatform & {
  /** A browser can always load its page anew. It keeps the address. */
  loadAnew(): void;
  /**
   * Call it before the page begins again for somebody else, and wait for it
   * before it loads anew: the address and the browser's notifications may name
   * something of the last person.
   */
  forgetPerson(): Promise<void>;
};

export const browserPlatform: BrowserPlatform = {
  isPhoneApp: false,
  canTalk: true,
  // Not yet: a call starts with a touch.
  hearsWakeWord: false,
  tellsLostCall: true,
  // It is only a name so far.
  leftOutAreas: ["clipboard"],
  registrationForm: () => "web_app",
  capabilities: async () => capabilities,
  // The core confirms a notification itself, once it is stored.
  appSendsReceipts: true,
  hasOwnServer: true,
  loadAnew,
  forgetPerson,
  pageAddresses: createPageAddresses(),
  systemNotifications,
  watchTappedNotification: tapped.watch,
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
  { loadAnew: _, forgetPerson: __, ...platform }: BrowserPlatform,
  reset: ResetApi,
): AppPlatform => ({ ...platform, reset });
