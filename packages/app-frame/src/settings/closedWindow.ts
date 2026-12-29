import type { ResetRunner } from "@heem/screens";

/**
 * The window of the settings, closed while a sign-out or a reset still waits
 * for home: it only goes out of sight. When that then does not work, the window
 * comes back, or the person thinks it did.
 */
export function closedWindow(
  runner: Pick<ResetRunner, "subscribe" | "getSnapshot">,
  window: { close: (isBusy: boolean) => void; show: () => void },
): { close: () => void } {
  let stopWaiting: (() => void) | undefined;
  return {
    close() {
      const { working, waiting, restartDue, failed } = runner.getSnapshot();
      // It works for some seconds: the window stays until that is over.
      if (working) return;
      const isBusy = waiting !== undefined || restartDue !== undefined;
      window.close(isBusy);
      if (!isBusy) return;
      stopWaiting?.();
      stopWaiting = runner.subscribe(() => {
        const now = runner.getSnapshot();
        // What had failed before the window closed, the person has seen.
        if (now.working || !now.failed || now.failed === failed) return;
        stopWaiting?.();
        stopWaiting = undefined;
        window.show();
      });
    },
  };
}
