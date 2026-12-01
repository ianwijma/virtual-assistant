// The axolotl: loaded once, then drawn by whichever canvas is on screen.
// Plain on purpose: it is the figure framework's step 1 ("a figure on the
// screen"), only as much as the glass trial needs.
import { type VRM, VRMLoaderPlugin } from "@pixiv/three-vrm";
import {
  createVRMAnimationClip,
  type VRMAnimation,
  VRMAnimationLoaderPlugin,
} from "@pixiv/three-vrm-animation";
import { useSyncExternalStore } from "react";
import {
  type AnimationAction,
  type AnimationClip,
  AnimationMixer,
  Box3,
  type Group,
  LoopOnce,
  LoopRepeat,
} from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

export type FigureState = "idle" | "listening" | "thinking";

/** The clip of each state: the .vrma (bones, face) and the part tracks. */
const CLIPS: Record<
  FigureState,
  { file: string; part: string; loop: boolean }
> = {
  idle: { file: "idle.vrma", part: "idle", loop: true },
  listening: { file: "listen.vrma", part: "listen", loop: false },
  thinking: { file: "think.vrma", part: "think", loop: true },
};
const FADE = 0.3; // seconds of crossfade between states

// ------------------------------------------------------------------ status

export interface FigureStatus {
  state: FigureState;
  speaking: boolean;
  /** "loading", "ready" or an error message. */
  phase: string;
}
let status: FigureStatus = { state: "idle", speaking: false, phase: "loading" };
const listeners = new Set<() => void>();
function setStatus(patch: Partial<FigureStatus>) {
  status = { ...status, ...patch };
  for (const l of listeners) l();
}
export function useFigureStatus(): FigureStatus {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => status,
  );
}

// ------------------------------------------------------------------ figure

export class Figure {
  readonly root: Group;
  /** The figure's box in its first idle pose, for framing the camera. */
  readonly bounds = new Box3();
  private readonly mixer: AnimationMixer;
  private readonly actions = new Map<FigureState, AnimationAction[]>();
  private current: FigureState = "idle";
  private lastStep = -1;
  private clock = 0;
  private nextBlink = 1.5;
  private blinkAt = -1;
  private mouth = 0;
  /** Clock time until which the mouth moves without sound (a failed Speak). */
  private silentUntil = -1;
  private audio: {
    ctx: AudioContext;
    analyser: AnalyserNode;
    buffer: AudioBuffer;
    source?: AudioBufferSourceNode;
    startedAt: number;
    samples: Float32Array<ArrayBuffer>;
  } | null = null;

  constructor(
    private readonly vrm: VRM,
    partClips: AnimationClip[],
    vrmaClips: Record<FigureState, AnimationClip>,
  ) {
    this.root = vrm.scene;
    this.root.traverse((o) => {
      o.frustumCulled = false;
    });
    this.mixer = new AnimationMixer(this.root);
    for (const s of Object.keys(CLIPS) as FigureState[]) {
      const part = partClips.find((c) => c.name === CLIPS[s].part);
      const list = [vrmaClips[s], ...(part ? [part] : [])].map((clip) => {
        const a = this.mixer.clipAction(clip);
        a.setLoop(
          CLIPS[s].loop ? LoopRepeat : LoopOnce,
          Number.POSITIVE_INFINITY,
        );
        a.clampWhenFinished = true;
        return a;
      });
      this.actions.set(s, list);
    }
    for (const a of this.actions.get("idle") ?? []) a.play();
    this.mixer.update(0);
    this.vrm.update(0);
    this.root.updateMatrixWorld(true);
    this.bounds.setFromObject(this.root, true);
  }

  /** Switch state with a short crossfade. */
  setState(next: FigureState) {
    if (next === this.current && status.state === next) return;
    const from = this.actions.get(this.current) ?? [];
    for (const a of from) a.fadeOut(FADE);
    for (const a of this.actions.get(next) ?? []) {
      a.reset().setEffectiveWeight(1).fadeIn(FADE).play();
    }
    this.current = next;
    setStatus({ state: next });
  }

  /** Play the sound; the mouth follows its loudness. Speaking uses idle. */
  async speak() {
    try {
      if (!this.audio) {
        const Ctx =
          window.AudioContext ??
          (window as unknown as { webkitAudioContext: typeof AudioContext })
            .webkitAudioContext;
        const ctx = new Ctx();
        const data = await (await fetch("/sound/speech.ogg")).arrayBuffer();
        const buffer = await ctx.decodeAudioData(data);
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 1024;
        analyser.connect(ctx.destination);
        this.audio = {
          ctx,
          analyser,
          buffer,
          startedAt: 0,
          samples: new Float32Array(analyser.fftSize),
        };
      }
      const a = this.audio;
      await a.ctx.resume();
      a.source?.stop();
      const source = a.ctx.createBufferSource();
      source.buffer = a.buffer;
      source.connect(a.analyser);
      source.onended = () => {
        if (a.source === source) {
          a.source = undefined;
          setStatus({ speaking: false });
        }
      };
      a.source = source;
      a.startedAt = a.ctx.currentTime;
      source.start();
      this.setState("idle");
      setStatus({ speaking: true });
    } catch (e) {
      // No sound (no decoder, no device): say so, and still move the mouth.
      console.error("speak failed", e);
      this.silentUntil = this.clock + 2.5;
      this.setState("idle");
      setStatus({ speaking: true, phase: "no sound (mouth only)" });
      window.setTimeout(() => {
        setStatus({ speaking: false });
        window.setTimeout(() => {
          if (status.phase.startsWith("no sound"))
            setStatus({ phase: "ready" });
        }, 4000);
      }, 2500);
    }
  }

  /** Advance once per frame time stamp, however many canvases ask. */
  step(nowMs: number) {
    if (nowMs === this.lastStep) return;
    const dt =
      this.lastStep < 0 ? 0 : Math.min(0.1, (nowMs - this.lastStep) / 1000);
    this.lastStep = nowMs;
    this.clock += dt;
    this.mixer.update(dt);

    const em = this.vrm.expressionManager;
    if (em) {
      // Blink at random intervals.
      if (this.blinkAt < 0 && this.clock >= this.nextBlink) {
        this.blinkAt = this.clock;
        this.nextBlink = this.clock + 2 + Math.random() * 4;
      }
      let blink = 0;
      if (this.blinkAt >= 0) {
        const t = (this.clock - this.blinkAt) / 0.18;
        if (t >= 1) this.blinkAt = -1;
        else blink = Math.sin(Math.PI * t);
      }
      em.setValue("blink", blink);

      // The mouth follows the loudness of the sound.
      let target = 0;
      const a = this.audio;
      if (a?.source) {
        a.analyser.getFloatTimeDomainData(a.samples);
        let sum = 0;
        for (const v of a.samples) sum += v * v;
        let rms = Math.sqrt(sum / a.samples.length);
        if (rms === 0) {
          // The analyser read silence (no sound device, a suspended context):
          // take the loudness from the decoded sound at the playing position.
          const data = a.buffer.getChannelData(0);
          const from = Math.floor(
            (a.ctx.currentTime - a.startedAt) * a.buffer.sampleRate,
          );
          let s2 = 0;
          let n = 0;
          for (
            let i = Math.max(0, from);
            i < Math.min(data.length, from + 1024);
            i++
          ) {
            s2 += data[i] * data[i];
            n++;
          }
          rms = n ? Math.sqrt(s2 / n) : 0;
        }
        target = Math.max(0, Math.min(1, (rms - 0.01) * 7));
      }
      if (!a?.source && this.clock < this.silentUntil)
        target = 0.35 + 0.4 * Math.abs(Math.sin(this.clock * 9));
      this.mouth += (target - this.mouth) * Math.min(1, dt * 18);
      em.setValue("aa", this.mouth);
    }
    this.vrm.update(dt);
  }
}

// ------------------------------------------------------------------ loading

const BASE = "/figure/";
let loading: Promise<Figure> | null = null;

/** Load the figure once; every later call gets the same one. */
export function loadFigure(): Promise<Figure> {
  if (!loading) {
    loading = doLoad().then(
      (f) => {
        setStatus({ phase: "ready" });
        return f;
      },
      (e) => {
        setStatus({ phase: `figure: ${String(e)}` });
        loading = null;
        throw e;
      },
    );
  }
  return loading;
}

/** For the keys and buttons of the trial bar. */
export function setFigureState(s: FigureState) {
  loadFigure()
    .then((f) => f.setState(s))
    .catch(() => {});
}
export function figureSpeak() {
  loadFigure()
    .then((f) => f.speak())
    .catch(() => {});
}

async function doLoad(): Promise<Figure> {
  const loader = new GLTFLoader();
  loader.register((p) => new VRMLoaderPlugin(p));
  loader.register((p) => new VRMAnimationLoaderPlugin(p));
  const vrmGltf = await loader.loadAsync(`${BASE}axolotl.vrm`);
  const vrm = vrmGltf.userData.vrm as VRM;
  const vrma = {} as Record<FigureState, AnimationClip>;
  for (const s of Object.keys(CLIPS) as FigureState[]) {
    const g = await loader.loadAsync(`${BASE}${CLIPS[s].file}`);
    const anims = g.userData.vrmAnimations as VRMAnimation[] | undefined;
    if (!anims?.[0]) throw new Error(`${CLIPS[s].file} holds no animation`);
    const clip = createVRMAnimationClip(anims[0], vrm);
    clip.name = `vrma-${s}`;
    vrma[s] = clip;
  }
  return new Figure(vrm, vrmGltf.animations, vrma);
}
