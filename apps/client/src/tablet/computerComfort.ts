// The computer's own volume and brightness, through the commands of
// apps/client/src-tauri/src/computer_comfort.

import { useCallback, useEffect, useRef, useState } from "react";

export type ComputerComfort = {
  /** Which sound output the volume is of. It goes back with a new volume. */
  sound_output_name: string | null;
  /** Null: no sound output was found. */
  volume_percent: number | null;
  /** Null: the brightness of the screen the app is on cannot be set. */
  brightness_percent: number | null;
  /** Whether the app is on a separate monitor, not on a built-in screen. */
  on_separate_monitor: boolean;
};

export type ComputerComfortApi = {
  /** Null where Heem cannot set either, such as on a personal computer. */
  read(): Promise<ComputerComfort | null>;
  /** False when it was not set, such as when another output is in use by now. */
  setVolume(soundOutputName: string, percent: number): Promise<boolean>;
  setBrightness(percent: number): Promise<void>;
};

/** The commands of the desktop app. A browser has none, and reads nothing. */
export const tauriComputerComfort: ComputerComfortApi = {
  async read() {
    if (!("__TAURI_INTERNALS__" in window)) return null;
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<ComputerComfort | null>("computer_comfort_read");
  },
  async setVolume(soundOutputName, volumePercent) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<boolean>("computer_volume_set", {
      soundOutputName,
      volumePercent,
    });
  },
  async setBrightness(brightnessPercent) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("computer_brightness_set", { brightnessPercent });
  },
};

/** How often the computer is asked what it has, while the settings are open. */
export const READ_EVERY_MS = 1000;
/** How long the slider keeps what was chosen before it follows the computer again. */
export const KEEP_CHOSEN_MS = 1500;

/**
 * Sends the newest value only, one at a time, so that the computer never falls
 * behind the finger during a drag.
 */
class NewestValue<Value> {
  private waiting: Value | undefined;
  private sending = false;
  private chosenAt = Number.NEGATIVE_INFINITY;

  constructor(private readonly set: (value: Value) => Promise<void>) {}

  /** Whether the slider still shows what was chosen, not a reading asked then. */
  isKept(askedAt: number): boolean {
    return this.sending || askedAt - this.chosenAt < KEEP_CHOSEN_MS;
  }

  /** Drops what still waits, and lets the slider follow the computer at once. */
  drop() {
    this.waiting = undefined;
    this.chosenAt = Number.NEGATIVE_INFINITY;
  }

  async choose(value: Value) {
    this.chosenAt = Date.now();
    this.waiting = value;
    if (this.sending) return;
    this.sending = true;
    while (this.waiting !== undefined) {
      const next = this.waiting;
      this.waiting = undefined;
      try {
        await this.set(next);
      } catch (error) {
        console.warn("comfort: could not set the computer", error);
      }
    }
    this.sending = false;
  }
}

export type ComputerComfortControls = {
  /** Undefined until the first answer. */
  comfort: ComputerComfort | null | undefined;
  /**
   * Somebody takes hold of the volume slider. What follows is for the output
   * in use now, and for no other that takes over during the drag.
   */
  holdVolume: () => void;
  chooseVolume: (percent: number) => void;
  chooseBrightness: (percent: number) => void;
};

/**
 * What the computer has now, also when it is changed outside Heem, and the way
 * to change it.
 */
export function useComputerComfort(
  api: ComputerComfortApi,
): ComputerComfortControls {
  const [comfort, setComfort] = useState<ComputerComfort | null>();
  const shown = useRef<ComputerComfort | null | undefined>(undefined);
  const heldOutput = useRef<string | null>(null);
  const show = useCallback((next: ComputerComfort | null) => {
    shown.current = next;
    setComfort(next);
  }, []);

  const readNow = useRef(() => {});
  const [volume] = useState(
    () =>
      new NewestValue<{ output: string; percent: number }>(async (value) => {
        if (await api.setVolume(value.output, value.percent)) return;
        volume.drop();
        readNow.current();
      }),
  );
  const [brightness] = useState(
    () => new NewestValue<number>((percent) => api.setBrightness(percent)),
  );

  useEffect(() => {
    let live = true;
    let timer: number | undefined;
    let newestRead = 0;
    const read = async () => {
      window.clearTimeout(timer);
      newestRead += 1;
      const thisRead = newestRead;
      const askedAt = Date.now();
      try {
        const now = await api.read();
        if (!live || thisRead !== newestRead) return;
        const before = shown.current;
        const next = now && { ...now };
        if (next && before) {
          if (next.sound_output_name !== before.sound_output_name)
            volume.drop();
          else if (volume.isKept(askedAt))
            next.volume_percent = before.volume_percent;
          // A screen that turns out not to let itself be set shows so.
          if (next.brightness_percent !== null && brightness.isKept(askedAt))
            next.brightness_percent = before.brightness_percent;
        }
        show(next);
      } catch (error) {
        console.warn("comfort: could not read the computer", error);
      }
      if (live && thisRead === newestRead)
        timer = window.setTimeout(read, READ_EVERY_MS);
    };
    readNow.current = () => {
      if (live) void read();
    };
    void read();
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [api, show, volume, brightness]);

  const holdVolume = useCallback(() => {
    heldOutput.current = shown.current?.sound_output_name ?? null;
  }, []);
  const chooseVolume = useCallback(
    (percent: number) => {
      const now = shown.current;
      const output = heldOutput.current ?? now?.sound_output_name;
      if (!now || !output || output !== now.sound_output_name) return;
      show({ ...now, volume_percent: percent });
      void volume.choose({ output, percent });
    },
    [show, volume],
  );
  const chooseBrightness = useCallback(
    (percent: number) => {
      const now = shown.current;
      if (!now) return;
      show({ ...now, brightness_percent: percent });
      void brightness.choose(percent);
    },
    [show, brightness],
  );

  return { comfort, holdVolume, chooseVolume, chooseBrightness };
}
