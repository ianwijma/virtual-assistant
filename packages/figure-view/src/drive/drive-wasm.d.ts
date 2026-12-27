// Adds `DriveHandle` to the types of `#heem-figure-wasm` (declared in
// `../wasm-module.d.ts`). This file is a module, so the declaration below
// merges with that one instead of replacing it.
export {};

declare module "#heem-figure-wasm" {
  /** One figure driven by the server's voice state, tags and speech. */
  export class DriveHandle {
    constructor(packageBytes: Uint8Array, seed: number);
    /**
     * The figure of an assistant's character record. `figureJson` is a
     * `FigureReference` as JSON. Throws when the package is another figure.
     */
    static forCharacter(
      packageBytes: Uint8Array,
      figureJson: string,
      seed: number,
    ): DriveHandle;
    /** The parts of the figure the device shows, such as `arms`. */
    setShownParts(parts: string[]): void;
    modelBytes(): Uint8Array;
    /** The optional meshes to hide: those the chosen choices do not show. */
    hiddenParts(): string[];
    /** The materials the chosen colours give another texture. */
    texturedMaterials(): string[];
    /** The PNG the chosen colours give this material. */
    textureBytes(material: string): Uint8Array;
    /** Show other choices on the figure as it stands: option name to choice name. */
    changeChoices(packageBytes: Uint8Array, optionsJson: string): void;
    /** Seconds that passed without a step, for a flight: it ends in time. */
    passMissedTime(seconds: number): void;
    stateNames(): string[];
    /** A `VoiceState` as JSON. */
    setVoiceState(json: string): void;
    /** Hold the asleep pose while nothing goes on, until called with `false`. */
    setAsleep(asleep: boolean): void;
    /** The figure sleeps and has come to rest: a few frames a second are enough. */
    sleepsSoundly(): boolean;
    /**
     * Look at a card for a moment. Where it is from the figure, as the person
     * sees the screen: 1 is a whole screen to the right, or up.
     */
    lookAtCard(right: number, up: number): void;
    /** A `TagEvent` as JSON. */
    addTagEvent(json: string): void;
    setSpeech(samples: Float32Array, sampleRate: number): void;
    /** The loudness (RMS) of the speech heard now, when the device plays it. */
    setHeardLoudness(loudness: number): void;
    /**
     * The sample rate of the stream, which tag moments count in. Call it
     * after `setSpeech` when the samples were resampled.
     */
    setTagSampleRate(sampleRate: number): void;
    /** The position, in seconds, the device reported as heard. */
    setConfirmedHeardSeconds(seconds: number): void;
    /**
     * How many characters of the reply text the page has shown; the tags at
     * a text offset fire when it reaches their offset.
     */
    setShownTextChars(shownChars: number): void;
    /** The device cut its playback short: tags not yet played are dropped. */
    speechPlaybackStopped(): void;
    clearSpeech(): void;
    /** `audioPosition` in seconds; below 0 means no sound. Returns a Pose as JSON. */
    step(dt: number, audioPosition: number): string;
    /** A `DriveStatus` as JSON. */
    status(): string;
    free(): void;
  }
}
