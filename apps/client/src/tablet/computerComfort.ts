// The computer's own volume and brightness, through the commands of
// apps/client/src-tauri/src/computer_comfort.

import { useCallback, useEffect, useRef, useState } from "react";

export type ComputerComfort = {
  /** Null: the computer has no sound output. */
  volume_percent: number | null;
  /** Null: the brightness of the screen the app is on cannot be set. */
  brightness_percent: number | null;
};

export type ComfortRow = keyof ComputerComfort;

export type ComputerComfortApi = {
  /** Null where Heem cannot set either, such as on a personal computer. */
  read(): Promise<ComputerComfort | null>;
  set(row: ComfortRow, percent: number): Promise<void>;
};

/** The commands of the desktop app. A browser has none, and reads nothing. */
export const tauriComputerComfort: ComputerComfortApi = {
  async read() {
    if (!("__TAURI_INTERNALS__" in window)) return null;
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<ComputerComfort | null>("computer_comfort_read");
  },
  async set(row, percent) {
    const { invoke } = await import("@tauri-apps/api/core");
    await (row === "volume_percent"
      ? invoke("computer_volume_set", { volumePercent: percent })
      : invoke("computer_brightness_set", { brightnessPercent: percent }));
  },
};

/** How often the computer is asked what it has, while the settings are open. */
export const READ_EVERY_MS = 1000;
/** How long the slider keeps what was chosen before it follows the computer again. */
export const KEEP_CHOSEN_MS = 1500;

/**
 * What the computer has now, also when it is changed outside Heem, and the way
 * to change it. While a slider is dragged only the newest value is sent, one
 * at a time, so the computer never falls behind the finger.
 */
export function useComputerComfort(
  api: ComputerComfortApi,
): [ComputerComfort | null, (row: ComfortRow, percent: number) => void] {
  const [comfort, setComfort] = useState<ComputerComfort | null>(null);
  const chosenAt = useRef<Partial<Record<ComfortRow, number>>>({});
  const waiting = useRef<Partial<Record<ComfortRow, number>>>({});
  const sending = useRef<Partial<Record<ComfortRow, boolean>>>({});

  useEffect(() => {
    let live = true;
    let timer: number | undefined;
    const read = async () => {
      const askedAt = Date.now();
      try {
        const now = await api.read();
        if (!live) return;
        // A slider somebody has just moved stays where it is.
        const isKept = (row: ComfortRow) =>
          sending.current[row] === true ||
          askedAt - (chosenAt.current[row] ?? Number.NEGATIVE_INFINITY) <
            KEEP_CHOSEN_MS;
        setComfort(
          (shown) =>
            now && {
              volume_percent:
                shown && isKept("volume_percent")
                  ? shown.volume_percent
                  : now.volume_percent,
              brightness_percent:
                // A screen that turns out not to let itself be set shows so.
                shown &&
                now.brightness_percent !== null &&
                isKept("brightness_percent")
                  ? shown.brightness_percent
                  : now.brightness_percent,
            },
        );
      } catch (error) {
        console.warn("comfort: could not read the computer", error);
      }
      if (live) timer = window.setTimeout(read, READ_EVERY_MS);
    };
    void read();
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [api]);

  const send = useCallback(
    async (row: ComfortRow) => {
      if (sending.current[row]) return;
      sending.current[row] = true;
      for (;;) {
        const percent = waiting.current[row];
        if (percent === undefined) break;
        delete waiting.current[row];
        try {
          await api.set(row, percent);
        } catch (error) {
          console.warn("comfort: could not set the computer", error);
        }
      }
      sending.current[row] = false;
    },
    [api],
  );

  const choose = useCallback(
    (row: ComfortRow, percent: number) => {
      chosenAt.current[row] = Date.now();
      waiting.current[row] = percent;
      setComfort((shown) => shown && { ...shown, [row]: percent });
      void send(row);
    },
    [send],
  );

  return [comfort, choose];
}
