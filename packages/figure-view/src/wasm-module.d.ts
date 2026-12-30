// Hand-written types for the wasm-bindgen output in `../wasm/` (git-ignored,
// made by `bun run --filter @heem/figure-view wasm:build`). `#heem-figure-wasm`
// is mapped to that file in the `imports` field of package.json. Declared here
// so the type check passes whether or not the folder exists.
declare module "#heem-figure-wasm" {
  export default function init(input?: unknown): Promise<unknown>;
  /** The still picture for the choices, `undefined` when the package holds none. */
  export function stillPicture(
    packageBytes: Uint8Array,
    choicesJson: string,
  ): Uint8Array | undefined;
  export class FigureHandle {
    constructor(packageBytes: Uint8Array, seed: number);
    modelBytes(): Uint8Array;
    stateNames(): string[];
    /** The optional meshes to hide: those the chosen choices do not show. */
    hiddenParts(): string[];
    setState(name: string): void;
    setSpeech(samples: Float32Array, sampleRate: number): void;
    clearSpeech(): void;
    /** `audioPosition` in seconds; below 0 means none. Returns a Pose as JSON. */
    step(dt: number, audioPosition: number): string;
    free(): void;
  }
  /** The figure driven by voice state and reply tags (`crates/figure/src/drive/wasm.rs`). */
  export class DriveHandle {
    constructor(packageBytes: Uint8Array, seed: number);
    static forCharacter(
      packageBytes: Uint8Array,
      figureJson: string,
      seed: number,
    ): DriveHandle;
    setShownParts(parts: string[]): void;
    modelBytes(): Uint8Array;
    hiddenParts(): string[];
    texturedMaterials(): string[];
    textureBytes(material: string): Uint8Array;
    changeChoices(packageBytes: Uint8Array, optionsJson: string): void;
    passMissedTime(seconds: number): void;
    stateNames(): string[];
    setVoiceState(json: string): void;
    setAsleep(asleep: boolean): void;
    sleepsSoundly(): boolean;
    lookAtCard(right: number, up: number): void;
    addTagEvent(json: string): void;
    setSpeech(samples: Float32Array, sampleRate: number): void;
    setHeardLoudness(loudness: number): void;
    setTagSampleRate(sampleRate: number): void;
    setConfirmedHeardSeconds(seconds: number): void;
    setShownTextChars(shownChars: number): void;
    speechPlaybackStopped(): void;
    clearSpeech(): void;
    /** `audioPosition` in seconds; below 0 means none. Returns a Pose as JSON. */
    step(dt: number, audioPosition: number): string;
    /** A `DriveStatus` as JSON. */
    status(): string;
    free(): void;
  }
}
