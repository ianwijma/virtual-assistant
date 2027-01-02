// What the device around the page offers. The screens reach it only through this
// interface: the installed app fills it in with Tauri (`tauriPlatform/`). A part
// that a device may lack is optional, and without it the screens leave out what
// needs it.
import type {
  Capabilities,
  DeviceForm,
  Notification,
  NotificationDelivered,
} from "@heem/bridge";
import type { ClosedCards, EnrolmentRecorder } from "@heem/screens";
import type { AssistantWindowApi } from "../assistantWindow/assistantWindowSettings";
import type { CardSurroundings } from "../notifications/cardSurroundings";
import type { AppUpdateApi } from "../settings/appUpdate";
import type { CardTextApi } from "../settings/cardText";
import type { CommandKeysApi } from "../settings/commandKeys";
import type { ListeningApi } from "../settings/listening";
import type { MicrophoneApi } from "../settings/microphone";
import type { PhoneSettingsApi } from "../settings/phoneSettings";
import type { ResetApi } from "../settings/resetApi";
import type { WebAppListeningApi } from "../settings/WebAppListeningPage";
import type { FoundServer } from "../setup/serverSearch";
import type { ComputerComfortApi } from "../tablet/computerComfort";

/** The same object as long as the page lives. */
export interface AppPlatform {
  /**
   * The installed app on an Android phone or tablet: it has the system's back
   * button, and plays its own notification sounds.
   */
  isPhoneApp: boolean;
  /**
   * A person can talk here. When not, nothing on the page starts a call, and
   * typing stays.
   */
  canTalk: boolean;
  /**
   * Whether this device hears the wake word now. When not, no screen says that
   * it can be spoken. It may change at any time. Left out: it always does.
   */
  hearsWakeWord?: {
    subscribe: (listener: () => void) => () => void;
    get: () => boolean;
  };
  /**
   * Whether a call that ended with its connection is told, with a button that
   * calls again. Left out: it is not.
   */
  tellsLostCall?: boolean;
  /** The keys of areas that this app does not have, in no menu and on no bar. */
  leftOutAreas?: readonly string[];
  /** The form this device registers with, asked when it does. */
  registrationForm(): DeviceForm;
  /**
   * The key by which home knows this browser again. Only a browser has one, and
   * only when it can keep it.
   */
  browserKey?(): string | undefined;
  /** What this device can do, as the app states it when it connects. */
  capabilities(): Promise<Capabilities>;
  /**
   * The app itself sends the receipts of the deliveries it took in, so the page
   * sends none.
   */
  appSendsReceipts: boolean;
  /**
   * The page comes from its server, and the core connects to that one by itself.
   * With no `watchServers` the set-up then asks for no server.
   */
  hasOwnServer?: boolean;
  /**
   * Loads the page anew, when home does not know this device any more. Without
   * it the page stays as it is.
   */
  loadAnew?(): void;
  /**
   * Each page has an address, and the person can go back and forward between
   * them. Only a browser has this.
   */
  pageAddresses?: PageAddresses;

  /**
   * Opens a web address in the person's browser. Rejects when that failed, also
   * when the address does not come. A browser opens a tab only at the touch
   * itself: call it there at once, with an address that may still be on its way.
   */
  openPage(url: string | Promise<string>): Promise<void>;
  /** The same for a page that a card points at. */
  openCardPage(url: string): Promise<void>;
  /** Opens an email in the person's own mail application. */
  openEmailInMail?(messageIdHeader: string | null): Promise<void>;
  /** Opens this app's page in the system's settings. */
  openAppSettings?(): void;

  /**
   * Watches for the home servers on the network, and gives the whole list each
   * time it changes. `walk` is the walk through the set-up of a development
   * build. `onFailed`: no search can run. Returns the way to stop. Without it
   * the address is typed, unless `hasOwnServer`.
   */
  watchServers?(
    walk: boolean,
    onServers: (servers: FoundServer[]) => void,
    onFailed: () => void,
  ): () => void;
  /** The recorder of the person's voice, and the cards about it they put away. */
  enrolment?: {
    recorder: EnrolmentRecorder;
    closedCards: ClosedCards;
    /**
     * Whether the browser gives no microphone, since it does not trust the
     * certificate of home. Left out: it does.
     */
    needsCertificate?(): boolean;
  };
  /** Opens the page that explains the certificate of home. Only a browser has it. */
  openCertificatePage?(): void;

  /** Takes over the system's back button. Returns the way to give it back. */
  onBackButton?(listener: () => void): () => void;
  fullScreen?: FullScreen;
  kiosk?: Kiosk;
  computerComfort?: ComputerComfortApi;
  tabletComfort?: TabletComfort;
  /** The light in the room. Undefined where there is no sensor. */
  currentLux?(): number | undefined;
  /**
   * Tells the id of each notification that the person touched in the system's
   * own list: at once for the touch that started the app. Returns the way to
   * stop.
   */
  watchTappedNotification?(onTap: (notificationId: string) => void): () => void;
  /**
   * The browser's own notifications, while the page is open but not in view.
   * Only a browser has this.
   */
  systemNotifications?: SystemNotifications;
  /**
   * Plays the sound of a notification on a household page, which has none of the
   * browser's own notifications. Silent where the browser allows no sound yet.
   */
  playHouseholdNotificationSound?(): void;

  reset: ResetApi;
  listening?: ListeningApi;
  microphone?: MicrophoneApi;
  /** The global keys of a computer. */
  commandKeys?: CommandKeysApi;
  /** What the cards of a computer show while the screen is shared. */
  cardText?: CardTextApi;
  /** The update of the desktop client itself. */
  appUpdate?: AppUpdateApi;
  /** What a phone or tablet keeps itself. */
  phoneSettings?: PhoneSettingsApi;
  /** When a web app hears the wake word. */
  webAppListening?: WebAppListeningApi;
  /** The switch "Full screen" of a household page. Only a browser has it. */
  fullScreenSwitch?: FullScreenSwitch;
  /** What a person chooses about the assistant's own window. */
  assistantWindowSettings?: AssistantWindowApi;

  cards?: DeviceCards;
  mainWindow?: MainWindow;
  launcher?: Launcher;
  otherWindows?: OtherWindows;
}

/**
 * - `unavailable`: the browser cannot show them, or it is not known yet.
 * - `offer`: the person can switch them on.
 * - `on` and `off`: what the person chose.
 * - `blocked_untold`: the person wants them and the browser blocks them, which
 *   nobody said "OK" to yet.
 * - `blocked`: the browser blocks them.
 */
export type SystemNotificationsState =
  | "unavailable"
  | "offer"
  | "on"
  | "off"
  | "blocked_untold"
  | "blocked";

/** The same functions as long as the page lives, to be called on their own. */
export interface SystemNotifications {
  subscribe: (listener: () => void) => () => void;
  state: () => SystemNotificationsState;
  /** Call it in the touch itself: the browser asks for leave only then. */
  turnOn: () => void;
  turnOff: () => void;
  /** "Not now". */
  postpone: () => void;
  /** "OK" to the bar that says that the browser blocks them. */
  acknowledgeBlocked: () => void;
  /** A delivery that is shown for the first time. */
  show: (delivered: NotificationDelivered) => void;
  update: (notification: Notification) => void;
  takeDown: (notificationId: string) => void;
}

/** The addresses of the pages, such as `timeline` or `settings/look`. */
export interface PageAddresses {
  /** The address now. None at the start address. */
  read(): string | undefined;
  /**
   * This page shows now. It comes after the page before it, or takes its place
   * with `inPlace`. The address that is there already changes nothing.
   */
  show(address: string, inPlace: boolean): void;
  /** The addresses the person can go back to, the nearest first. */
  before(): readonly string[];
  /** Goes that many pages back, without asking to leave this one. */
  goBack(steps: number): void;
  /**
   * Something that a Back closes, such as a sheet, opened on this page: that Back
   * must come here, also on the first page, where it would leave Heem.
   */
  hold(): void;
  /** The person went back or forward. Returns the way to stop. */
  onChange(listener: {
    /** Words would be lost: the browser asks before it leaves Heem. */
    holdsInput(): boolean;
    /**
     * Asked before this page is left. `go` runs at once, or after an answer.
     * Until then the address stays that of the page that shows.
     */
    leave(address: string | undefined, go: () => void): void;
    goTo(address: string | undefined): void;
  }): () => void;
}

/** The full screen of the app's window. A failure is only logged. */
export interface FullScreen {
  set(on: boolean): void;
  toggle(): void;
}

/** The same functions as long as the page lives, to be called on their own. */
export interface FullScreenSwitch {
  subscribe: (listener: () => void) => () => void;
  /** Undefined where the browser cannot, or has no bars to hide. */
  isOn: () => boolean | undefined;
  /** Call it in the touch itself: the browser allows it only then. */
  choose: (isOn: boolean) => void;
}

/** The brightness and volume of a household tablet, each from 0 to 100. */
export interface TabletComfort {
  setBrightnessPercent(percent: number): void;
  setVolumePercent(percent: number): void;
}

/** Holds a household tablet in the app. */
export interface Kiosk {
  hold(): void;
  /**
   * Lets the tablet leave again. The app does so only once, right after the
   * server accepted an admin's code, and rejects otherwise.
   */
  leave(): Promise<void>;
  /**
   * Lets the tablet leave because an admin switched kiosk mode off. The app
   * looks that up itself, and does nothing when it is on.
   */
  leaveIfSwitchedOff(): Promise<void>;
}

/** What the device does for the cards of notifications. */
export interface DeviceCards {
  /** The cards have a window of their own: the page with the areas draws none. */
  apart: boolean;
  /** The sound of a delivery shown for the first time. */
  playNotificationSound(arrival: NotificationDelivered["arrival"]): void;
  /** The sound of a clipboard item another device sent here. */
  playSentItemSound(): void;
  /** `onFailed`: the device cannot say it. Returns the way to stop. */
  watchSurroundings(
    listener: (surroundings: CardSurroundings) => void,
    onFailed: () => void,
  ): () => void;
  /** The person has the Timers area in front of them, or not any more. */
  tellTimersInSight(inSight: boolean): void;
  /**
   * The card of a ringing timer was clicked: opens the timers when this device
   * is set to do so. False when the click stops the timer.
   */
  openTimersByClick(): Promise<boolean>;
  /** The person wants to talk by a key while the microphone is muted. */
  onTalkWhileMuted(listener: () => void): () => void;
}

/** The main window of a computer. */
export interface MainWindow {
  /** The window is named after what it shows. */
  tellShown(isSettings: boolean): void;
  /** `isBusy`: something still runs in the page, so it only goes out of sight. */
  close(isBusy: boolean): void;
  showAgain(): void;
  /** The person closes the window: the page does it, and nothing else. */
  onCloseRequested(listener: () => void): () => void;
}

/** What a part of the app asks to open. */
export type LauncherCommand =
  | { command: "open_area"; area_key: string }
  | { command: "open_settings" };

/** The launcher of a computer, as the main window sees it. */
export interface Launcher {
  /** It has every area: the main window is the set-up and the settings only. */
  hasAreas: boolean;
  /** What is asked of the main window. */
  onCommand(listener: (command: LauncherCommand) => void): () => void;
  /** The set-up is over: the launcher opens and the main window goes away. */
  openAfterSetUp(): void;
}

/** What the windows of the app tell each other of the areas and the assistant. */
export interface OtherWindows {
  announcePinnedAreas(keys: readonly string[]): void;
  /** Asks for the four that another window shows. It may never answer. */
  requestPinnedAreas(listener: (keys: string[]) => void): void;
  onPinnedAreasChanged(listener: (keys: string[]) => void): () => void;
  announceShownAssistant(assistantId: string): void;
  announcePickedAssistant(assistantId: string): void;
  onShownAssistantChanged(listener: (assistantId: string) => void): () => void;
  onAssistantPicked(listener: (assistantId: string) => void): () => void;
}
