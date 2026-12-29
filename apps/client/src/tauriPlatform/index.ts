// What the installed app offers the screens: the commands, events and plugins of
// Tauri behind `AppPlatform`, one file for each group.
import { type AppPlatform, deviceForm } from "@heem/app-frame/platform";
import {
  assistantApart,
  tauriAssistantWindowApi,
} from "../assistantWindow/assistantWindow";
import {
  androidComfort,
  currentLux,
  watchTappedNotification,
} from "./androidShell";
import { tauriAppUpdateApi } from "./appUpdate";
import { onBackButton } from "./backButton";
import { deviceCapabilities } from "./capabilities";
import { tauriCards } from "./cards";
import { tauriCardTextApi } from "./cardText";
import { tauriCommandKeysApi } from "./commandKeys";
import { tauriComputerComfort } from "./computerComfort";
import {
  openAppSettings,
  tauriClosedCards,
  tauriEnrolmentRecorder,
} from "./enrolment";
import { tauriFullScreen } from "./fullScreen";
import { isPhone } from "./isPhone";
import { tauriKiosk } from "./kiosk";
import { tauriListeningApi } from "./listening";
import { tauriMicrophoneApi } from "./microphone";
import { mockPlatform } from "./mock";
import { openCardPage, openEmailInMail, openPage } from "./openPage";
import { tauriPhoneSettingsApi } from "./phoneSettings";
import { tauriResetApi } from "./reset";
import { watchServers } from "./serverSearch";
import { tauriLauncher, tauriMainWindow, tauriOtherWindows } from "./windows";

function tauriPlatform(): AppPlatform {
  return {
    canTalk: true,
    registrationForm: deviceForm,
    capabilities: deviceCapabilities,
    // The native side sends them, only of what the device's own list wrote: one
    // it could not write stays unconfirmed, so the server sends it again and
    // the list takes it. The page shows deliveries the list may lack.
    appSendsReceipts: true,
    loadAnew: () => location.replace(location.pathname),
    openPage,
    openCardPage,
    watchServers,
    enrolment: {
      recorder: tauriEnrolmentRecorder(),
      closedCards: tauriClosedCards(),
    },
    fullScreen: tauriFullScreen,
    kiosk: tauriKiosk,
    reset: tauriResetApi(),
    listening: tauriListeningApi(),
    microphone: tauriMicrophoneApi(),
    cards: tauriCards,
    launcher: tauriLauncher,
    otherWindows: tauriOtherWindows,
    ...(isPhone()
      ? {
          isPhoneApp: true,
          openAppSettings,
          onBackButton,
          tabletComfort: androidComfort,
          currentLux,
          watchTappedNotification,
          phoneSettings: tauriPhoneSettingsApi(),
        }
      : {
          isPhoneApp: false,
          openEmailInMail,
          computerComfort: tauriComputerComfort,
          commandKeys: tauriCommandKeysApi(),
          cardText: tauriCardTextApi(),
          appUpdate: tauriAppUpdateApi(),
          assistantWindowSettings: assistantApart
            ? tauriAssistantWindowApi()
            : undefined,
          mainWindow: tauriMainWindow,
        }),
  };
}

// The fakes are for a development build in a browser: the build only leaves a
// fake out where it sees `DEV` itself.
export const platform: AppPlatform =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)
    ? mockPlatform()
    : tauriPlatform();
