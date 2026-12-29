import type { PhoneSettingsApi } from "../settings/phoneSettings";

/** The commands of apps/client/src-tauri/src/phone_voice.rs. */
export function tauriPhoneSettingsApi(): PhoneSettingsApi {
  const command = async <T>(name: string, given?: Record<string, unknown>) => {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(name, given);
  };
  return {
    listening: () => command("phone_listening_read"),
    chooseListening: (setting) =>
      command("phone_listening_choose", { setting }),
    ringsThroughDoNotDisturb: () =>
      command("phone_alarm_rings_through_do_not_disturb"),
    ringThroughDoNotDisturb: (rings) =>
      command("phone_alarm_ring_through_do_not_disturb", { rings }),
    allowThroughDoNotDisturb: () => {
      void command("open_do_not_disturb_settings").catch(() => {});
    },
    canShowAlarms: () => command("phone_alarm_can_show"),
    openAppSettings: () => {
      void command("open_app_settings").catch(() => {});
    },
  };
}
