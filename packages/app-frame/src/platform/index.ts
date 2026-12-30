// What the device around the page offers, for the app that fills it in. Every
// page loads this, so it holds little more than types.
export type {
  AssistantWindowApi,
  AssistantWindowSettings,
} from "../assistantWindow/assistantWindowSettings";
export type { CardSurroundings } from "../notifications/cardSurroundings";
export type {
  AppRelease,
  AppUpdateApi,
  AppUpdateStatus,
  AppUpgrade,
} from "../settings/appUpdate";
export type { CardTextApi } from "../settings/cardText";
export type {
  CommandKeysApi,
  CommandKeysStatus,
} from "../settings/commandKeys";
export type { ListeningApi, ListeningStatus } from "../settings/listening";
export type { MicrophoneApi, MicrophoneInput } from "../settings/microphone";
export type { PhoneSettingsApi } from "../settings/phoneSettings";
export type { ResetApi } from "../settings/resetApi";
export type { WebAppListeningApi } from "../settings/WebAppListeningPage";
export { deviceForm } from "../setup/device-form";
export type { FoundServer } from "../setup/serverSearch";
export type {
  ComputerComfort,
  ComputerComfortApi,
} from "../tablet/computerComfort";
export { PlatformProvider } from "./PlatformProvider";
export type * from "./platform";
