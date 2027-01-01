// What a browser offers the shared screens. What it lacks is left out, and the
// screens leave out what needs it.
import type { AppPlatform, ResetApi } from "@heem/app-frame/platform";
import { type Bridge, browserKey } from "@heem/bridge";
import { createKeptPage, type KeptPage } from "../keptPage/keptPage";
import { createBrowserRecorder } from "../sound/browserRecorder";
import type { BrowserSound } from "../sound/browserSound";
import { browserSoundDevices } from "../sound/soundDevices";
import { capabilities } from "./capabilities";
import { createClosedCards } from "./closedCards";
import { createFullScreen } from "./fullScreen";
import { keptChoice } from "./keptChoice";
import { playNotificationSound } from "./notificationSound";
import { openPage } from "./openPage";
import { createPageAddresses, forgetAddress } from "./pageAddresses";
import {
  type BrowserSystemNotifications,
  createSystemNotifications,
  notifyingBrowser,
} from "./systemNotifications";
import { createTappedNotifications } from "./tappedNotifications";
import {
  type BrowserListening,
  createWebAppListening,
} from "./webAppListening";

const loadAnew = () => window.location.reload();

/** A browser that never answers holds no reset up. */
const TAKE_DOWN_WAIT_MS = 1500;

const keptPage = createKeptPage();
const systemNotifications = createSystemNotifications(
  notifyingBrowser(keptPage.whenRunning),
);
const tapped = createTappedNotifications();
export const browserFullScreen = createFullScreen(document);
/** "OK" was said to the bar about a screen that may turn off. */
export const screenNoticeAnswer = keptChoice<"ok">(
  "heem.web-app.screen-notice",
  ["ok"],
);
/** "OK" was said to the bar that Heem now opens without home. */
export const readyNoticeAnswer = keptChoice<"ok">("heem.web-app.ready-notice", [
  "ok",
]);

async function forgetPerson() {
  forgetAddress();
  tapped.forget();
  browserFullScreen.forget();
  screenNoticeAnswer.keep(undefined);
  readyNoticeAnswer.keep(undefined);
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
  /**
   * A browser can always load its page anew. It keeps the address, and the page
   * where the browser has it: `keptPage.loadNewest` gets one that fits home.
   */
  loadAnew(): void;
  keptPage: KeptPage;
  /**
   * Call it before the page begins again for somebody else, and wait for it
   * before it loads anew: the address and the browser's notifications may name
   * something of the last person.
   */
  forgetPerson(): Promise<void>;
  systemNotifications: BrowserSystemNotifications;
};

export const browserPlatform: BrowserPlatform = {
  isPhoneApp: false,
  canTalk: true,
  tellsLostCall: true,
  // It is only a name so far.
  leftOutAreas: ["clipboard"],
  registrationForm: () => "web_app",
  browserKey,
  capabilities: async () => capabilities,
  // The core confirms a notification itself, once it is stored.
  appSendsReceipts: true,
  hasOwnServer: true,
  loadAnew,
  keptPage,
  forgetPerson,
  pageAddresses: createPageAddresses(),
  systemNotifications,
  playHouseholdNotificationSound: () => void playNotificationSound(),
  fullScreenSwitch: browserFullScreen,
  watchTappedNotification: tapped.watch,
  openPage,
  openCardPage: openPage,
  // Home serves it without a certificate, on the plain address.
  openCertificatePage: () =>
    void openPage(`http://${window.location.hostname}/`),
  // Only the frame resets, and that has the one of its core.
  reset: {
    begin: async () => {
      throw new Error("the web app is reset through its core");
    },
    restart: async () => loadAnew(),
  },
};

export type FramePlatform = AppPlatform & { webAppListening: BrowserListening };

/**
 * The platform of the frame and the set-up on one core. A reset depends on what
 * home answered there, and the voice is recorded through its sound. It cannot
 * load the page anew: `followSignIn` does that, once the browser has stored that
 * home removed it.
 */
export const platformOfFrame = (
  { loadAnew: _, forgetPerson: __, ...platform }: BrowserPlatform,
  core: { reset: ResetApi; bridge: Bridge; sound: BrowserSound },
): FramePlatform => ({
  ...platform,
  reset: core.reset,
  hearsWakeWord: {
    subscribe: core.sound.subscribe,
    get: core.sound.hearsWakeWord,
  },
  webAppListening: createWebAppListening(core.bridge, core.sound),
  enrolment: {
    recorder: createBrowserRecorder(core.sound),
    closedCards: createClosedCards(core.bridge),
    needsCertificate: () => !browserSoundDevices.mayOpenMicrophone(),
  },
});
