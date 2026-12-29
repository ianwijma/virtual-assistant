import type { AppUpdateApi } from "@heem/app-frame/platform";
import { onDesktopEvent } from "./desktopEvent";

/** The desktop's commands and events of its own update. */
export function tauriAppUpdateApi(): AppUpdateApi {
  const invoke = async <Answer>(
    name: string,
    args?: Record<string, unknown>,
  ) => {
    const core = await import("@tauri-apps/api/core");
    return core.invoke<Answer>(name, args);
  };
  // What a command answers also comes as the event, which is what is followed.
  const run = async (name: string, args?: Record<string, unknown>) => {
    await invoke(name, args);
  };
  return {
    read: () => invoke("app_update_status"),
    check: () => run("check_app_update"),
    allowReleaseCandidates: (allowed) =>
      run("set_release_candidates_allowed", { allowed }),
    startUpgrade: (version) => run("start_app_upgrade", { version }),
    cancelUpgrade: () => run("cancel_app_upgrade"),
    openUpdateScreen: () => run("open_update_screen"),
    onStatus: (callback, onSubscribed) =>
      onDesktopEvent("app-update-status", callback, onSubscribed),
    onOpenUpdateScreen: (callback) =>
      onDesktopEvent("open-update-screen", callback),
  };
}
