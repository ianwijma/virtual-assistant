// The applications installed on this computer, found by name in the launcher
// and started with Enter. The desktop indexes their desktop entries
// (`apps/client/src-tauri/src/applications/`); a plain browser has none.

import { AppWindow } from "@heem/assets/icons";
import type { LauncherAction } from "./actions";

/** What the desktop tells of an installed application. */
export type LauncherApplication = {
  desktop_file_id: string;
  application_name: string;
};

const inTauri = "__TAURI_INTERNALS__" in globalThis;

/** The installed applications, after a fresh scan. Empty outside the desktop. */
export async function fetchApplications(): Promise<LauncherApplication[]> {
  if (!inTauri) return [];
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<LauncherApplication[]>("launcher_applications");
}

/** Start the application with this desktop file ID. */
export async function launchApplication(desktopFileId: string): Promise<void> {
  if (!inTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("launch_application", { desktopFileId });
}

/**
 * One action per installed application. The name carries the desktop file ID,
 * so its use is counted and ordered like any action's.
 */
export function applicationActions(
  applications: readonly LauncherApplication[],
  launch: (desktopFileId: string) => void,
): LauncherAction[] {
  return applications.map((application) => ({
    name: `application:${application.desktop_file_id}`,
    title: application.application_name,
    icon: AppWindow,
    keywords: [],
    run: () => launch(application.desktop_file_id),
  }));
}
