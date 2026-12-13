// How often each action of the launcher is run on this device. The order of
// the list follows it. The desktop keeps it in its own store; nothing goes to
// the server.

export type LauncherUsage = {
  /** The use of each action, by action name; recent use weighs more. */
  scores(): Promise<Map<string, number>>;
  /** Note that an action was run. */
  used(actionName: string): Promise<void>;
};

type ActionScore = { action_name: string; score: number };

/** The desktop's commands (`apps/client/src-tauri/src/launcher.rs`). */
export function tauriLauncherUsage(): LauncherUsage {
  return {
    async scores() {
      const { invoke } = await import("@tauri-apps/api/core");
      const scores = await invoke<ActionScore[]>("launcher_action_scores");
      return new Map(scores.map((entry) => [entry.action_name, entry.score]));
    },
    async used(actionName) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("launcher_action_used", { actionName });
    },
  };
}

/** For a plain browser: kept in memory, each use counting 3 as a recent one does. */
export function memoryLauncherUsage(): LauncherUsage {
  const kept = new Map<string, number>();
  return {
    async scores() {
      return new Map(kept);
    },
    async used(actionName) {
      kept.set(actionName, (kept.get(actionName) ?? 0) + 3);
    },
  };
}
