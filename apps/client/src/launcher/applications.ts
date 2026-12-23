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

/**
 * The own icons of these applications, as image addresses by desktop file ID.
 * An application whose icon is not found, too big or not an image is left out.
 */
export async function fetchApplicationIcons(
  desktopFileIds: readonly string[],
): Promise<Record<string, string>> {
  if (!inTauri || desktopFileIds.length === 0) return {};
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Record<string, string>>("launcher_application_icons", {
    desktopFileIds,
  });
}

/** Start the application with this desktop file ID. */
export async function launchApplication(desktopFileId: string): Promise<void> {
  if (!inTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("launch_application", { desktopFileId });
}

/** The start of an application action's name; the desktop file ID follows. */
export const applicationActionPrefix = "application:";

/** How many icons one ask names. */
export const iconBatchSize = 16;

/** The next few desktop file IDs, in order, whose icons were not asked for yet. */
export function nextIconBatch(
  wanted: readonly string[],
  asked: ReadonlySet<string>,
): string[] {
  return wanted.filter((id) => !asked.has(id)).slice(0, iconBatchSize);
}

/**
 * Start an application, and only when that worked note its use (a start that
 * fails is not a use). Rejects with the start's error.
 */
export async function startApplicationAndNoteUse(
  launch: (desktopFileId: string) => Promise<void>,
  used: (actionName: string) => Promise<void>,
  desktopFileId: string,
): Promise<void> {
  await launch(desktopFileId);
  await used(`${applicationActionPrefix}${desktopFileId}`);
}

/**
 * One action per installed application. The name carries the desktop file ID,
 * so its use is counted and ordered like any action's. `icons` holds the
 * applications' own icons by desktop file ID; one without shows the default.
 */
export function applicationActions(
  applications: readonly LauncherApplication[],
  launch: (desktopFileId: string) => void,
  icons: Readonly<Record<string, string>> = {},
): LauncherAction[] {
  return applications.map((application) => ({
    name: `${applicationActionPrefix}${application.desktop_file_id}`,
    title: application.application_name,
    icon: AppWindow,
    iconUrl: icons[application.desktop_file_id],
    keywords: [],
    run: () => launch(application.desktop_file_id),
  }));
}

/** One use of an application counts as this much of a use of an action. */
export const applicationUseWeight = 0.75;

/**
 * The applications for the list before anything is typed: only those started
 * from the launcher at least once, each ranked by three quarters of its use.
 * The returned scores replace the used ones for that ordering; an action wins
 * a tie, as the applications come after the actions.
 */
export function applicationsBeforeTyping(
  actions: readonly LauncherAction[],
  scores: ReadonlyMap<string, number>,
): { actions: LauncherAction[]; scores: Map<string, number> } {
  const ranking = new Map(scores);
  const used = actions.filter((action) => (scores.get(action.name) ?? 0) > 0);
  for (const action of used) {
    ranking.set(
      action.name,
      (scores.get(action.name) ?? 0) * applicationUseWeight,
    );
  }
  return { actions: used, scores: ranking };
}
