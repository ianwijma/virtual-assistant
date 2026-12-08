// Adds `DriveHandle` to the types of `#heem-figure-wasm` (declared in
// `../wasm-module.d.ts`). This file is a module, so the declaration below
// merges with that one instead of replacing it.
export {};

declare module "#heem-figure-wasm" {
  /** One figure driven by the server's voice state, tags and speech. */
  export class DriveHandle {
    constructor(packageBytes: Uint8Array, seed: number);
    modelBytes(): Uint8Array;
    /** The optional meshes to hide: those the chosen choices do not show. */
    hiddenParts(): string[];
    stateNames(): string[];
    /** A `VoiceState` as JSON. */
    setVoiceState(json: string): void;
    /** A `TagEvent` as JSON. */
    addTagEvent(json: string): void;
    setSpeech(samples: Float32Array, sampleRate: number): void;
    clearSpeech(): void;
    /** `audioPosition` in seconds; below 0 means no sound. Returns a Pose as JSON. */
    step(dt: number, audioPosition: number): string;
    /** A `DriveStatus` as JSON. */
    status(): string;
    free(): void;
  }
}
