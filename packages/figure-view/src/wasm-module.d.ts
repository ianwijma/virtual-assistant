// Hand-written types for the wasm-bindgen output in `../wasm/` (git-ignored,
// made by `bun run --filter @heem/figure-view wasm:build`). `#heem-figure-wasm`
// is mapped to that file in the `imports` field of package.json. Declared here
// so the type check passes whether or not the folder exists.
declare module "#heem-figure-wasm" {
  export default function init(input?: unknown): Promise<unknown>;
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
}
