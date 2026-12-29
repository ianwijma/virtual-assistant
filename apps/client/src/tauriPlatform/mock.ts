import { type AppPlatform, deviceForm } from "@heem/app-frame/platform";
import {
  appUpdateFromUrl,
  commandKeysFromUrl,
  fakeAppUpdateApi,
  fakeAssistantWindowApi,
  fakeCardTextApi,
  fakeCommandKeysApi,
  fakeListeningApi,
  fakeMicrophoneApi,
  fakeResetApi,
  previewFromUrl,
} from "@heem/app-frame/settings";
import { androidComfort, currentLux } from "./androidShell";
import { deviceCapabilities } from "./capabilities";
import { tauriComputerComfort } from "./computerComfort";
import { tauriClosedCards, tauriEnrolmentRecorder } from "./enrolment";
import { tauriKiosk } from "./kiosk";
import { openCardPage, openEmailInMail, openPage } from "./openPage";
import { watchServers } from "./serverSearch";

/**
 * A development build in a browser. It has fakes for the settings of a
 * computer; a command of the app that has none fails there. Other windows, the
 * cards' own side and the back button are not there. In a browser
 * `?listening=set` and the like start in a state of the design.
 */
export function mockPlatform(): AppPlatform {
  return {
    isPhoneApp: false,
    canTalk: true,
    registrationForm: deviceForm,
    capabilities: deviceCapabilities,
    appSendsReceipts: false,
    openPage,
    openCardPage,
    openEmailInMail,
    watchServers,
    enrolment: {
      recorder: tauriEnrolmentRecorder(),
      closedCards: tauriClosedCards(),
    },
    kiosk: tauriKiosk,
    computerComfort: tauriComputerComfort,
    tabletComfort: androidComfort,
    currentLux,
    reset: fakeResetApi(),
    listening: fakeListeningApi(previewFromUrl(location.search).status),
    microphone: fakeMicrophoneApi(),
    commandKeys: fakeCommandKeysApi(commandKeysFromUrl(location.search)),
    cardText: fakeCardTextApi(),
    appUpdate: fakeAppUpdateApi(appUpdateFromUrl(location.search)),
    assistantWindowSettings: fakeAssistantWindowApi(),
  };
}
