// Hand-written types for the wasm-bindgen output in `../wasm/` (git-ignored,
// made by `just wasm-bundle`). `#heem-bridge-wasm` is mapped to that file in
// the `imports` field of package.json. Declared here so the type check passes
// whether or not the folder exists.
declare module "#heem-bridge-wasm" {
  export default function init(): Promise<unknown>;
  export class WasmBridge {
    constructor(
      onMessage: (text: string) => void,
      tabText: string | null,
      saveTab: (text: string) => void,
    );
    send(text: string): Promise<void>;
  }
}

// The same for `../wasm-app/`, made by `just wasm-bundle-app`: the core that
// keeps the saved copy in the browser.
declare module "#heem-bridge-wasm-app" {
  export default function init(): Promise<unknown>;
  export class WasmBridge {
    private constructor();
    /** Rejects with an `Error` that has the field `reason`. */
    static openSavedCopy(
      onMessage: (text: string) => void,
      onNotice: (notice: import("./worker-core").CoreNotice) => void,
      databaseName: string,
      capabilitiesJson: string,
    ): Promise<WasmBridge>;
    /** Rejects as `openSavedCopy` does. */
    static clearSavedCopy(databaseName: string): Promise<void>;
    send(text: string): Promise<void>;
    setSpeaker(
      speaker: ((what: import("./core-sound").ToSpeaker) => void) | undefined,
    ): void;
    speechHeard(round: number, samples: number): void;
    setListening(isListening: boolean, isForWakeWord: boolean): void;
    microphoneFrame(bytes: Uint8Array): void;
    microphoneQuiet(): void;
    startTake(recordingNumber: number, isWakeWord: boolean): void;
    endRecording(): void;
  }
}
