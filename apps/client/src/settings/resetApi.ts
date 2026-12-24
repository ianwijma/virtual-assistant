// Reset and sign out: the commands of apps/client/src-tauri/src/reset/mod.rs
// behind a small interface, and a fake for a plain browser.
import type { ResetKind } from "@heem/screens";

export interface ResetApi {
  /**
   * Note what the next start clears. Rejects when it may not or cannot; the
   * app's command rejects with a `BeginRefusal` of `@heem/screens`.
   */
  begin(kind: ResetKind, options?: { needsAnswer?: boolean }): Promise<void>;
  restart(): Promise<void>;
}

/** The commands of the app. */
export function tauriResetApi(): ResetApi {
  return {
    async begin(kind, options) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("reset_begin", { kind, needsAnswer: options?.needsAnswer });
    },
    async restart() {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("reset_restart");
    },
  };
}

/**
 * A browser has nothing to clear and no server that says yes: a reset seems
 * to work, a sign out is refused.
 */
export function fakeResetApi(): ResetApi {
  return {
    async begin(kind, options) {
      if (kind === "sign_out" || options?.needsAnswer)
        throw new Error("The server has not removed this device.");
    },
    async restart() {},
  };
}
