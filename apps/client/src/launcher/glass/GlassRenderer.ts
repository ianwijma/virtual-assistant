import {
  Camera,
  CustomBlending,
  LinearFilter,
  Mesh,
  OneMinusSrcAlphaFactor,
  PlaneGeometry,
  RGBAFormat,
  Scene,
  ShaderMaterial,
  type Texture,
  UnsignedByteType,
  Vector2,
  Vector3,
  Vector4,
  WebGLRenderer,
  WebGLRenderTarget,
  ZeroFactor,
} from "three";
import { FullScreenQuad } from "three/addons/postprocessing/Pass.js";
import type { GlassRect } from "./registry";
import {
  BACKDROP_FRAG,
  BLIT_FRAG,
  BLUR_FRAG,
  DOWN_FRAG,
  ERASE_FRAG,
  FULL_VERT,
  GLASS_FRAG,
  RECT_VERT,
} from "./shaders";
import type { GlassTokens, Rgba } from "./tokens";

export interface FrameInput {
  rects: readonly GlassRect[];
  tokens: GlassTokens;
  /** Seconds of the drift; the same instant every frame when motion is off. */
  time: number;
}

// The three blobs of our backdrop: the centre and half sizes as fractions of
// the field, how far each drifts (fractions of its own size), its scale at the
// far end, and the length of one way (seconds).
const BLOBS = [
  { c: [0.2, 0.2], r: [0.4, 0.55], to: [0.4, 0.3], s: 1.15, dur: 38 },
  { c: [0.845, 0.25], r: [0.375, 0.5], to: [-0.45, 0.4], s: 0.9, dur: 46 },
  { c: [0.525, 1.1], r: [0.475, 0.45], to: [-0.3, -0.25], s: 1.2, dur: 52 },
] as const;

// WebKit's backdrop-filter: blur(16px) looks like a Gaussian of about 10 px,
// so the canvas uses 0.6 of the token.
const BLUR_MATCH = 0.6;

/** ease-in-out, alternate: 0 -> 1 -> 0 over twice `dur`. */
function drift(t: number, dur: number): number {
  const x = (t / dur) % 2;
  const p = x < 1 ? x : 2 - x;
  // cubic-bezier(.42, 0, .58, 1) is close to smootherstep.
  return p * p * p * (p * (p * 6 - 15) + 10);
}

function mat(vert: string, frag: string, uniforms: ShaderMaterial["uniforms"]) {
  return new ShaderMaterial({
    vertexShader: vert,
    fragmentShader: frag,
    uniforms,
    depthTest: false,
    depthWrite: false,
  });
}

function target(w: number, h: number) {
  return new WebGLRenderTarget(Math.max(1, w), Math.max(1, h), {
    minFilter: LinearFilter,
    magFilter: LinearFilter,
    format: RGBAFormat,
    type: UnsignedByteType,
    depthBuffer: false,
  });
}

/**
 * One canvas: our backdrop, clipped to each glass panel, and the glass of each
 * panel over a blur of that backdrop.
 */
export class GlassRenderer {
  readonly renderer: WebGLRenderer;
  private w = 1; // device pixels
  private h = 1;
  private cssW = 1;
  private cssH = 1;
  private dpr = 1;
  private rtScene = target(1, 1);
  private rtHalf = target(1, 1);
  private rtQuarter = target(1, 1);
  private rtBlur = target(1, 1);
  private rtTmp = target(1, 1);
  private readonly backdrop: FullScreenQuad;
  private readonly down: FullScreenQuad;
  private readonly blur: FullScreenQuad;
  private readonly composite = new Scene();
  private readonly camera = new Camera();
  private readonly blits: Mesh[] = [];
  private readonly quads: Mesh[] = [];
  private readonly erasers: Mesh[] = [];
  private readonly geometry = new PlaneGeometry(2, 2);

  constructor(canvas: HTMLCanvasElement) {
    this.renderer = new WebGLRenderer({
      canvas,
      alpha: true,
      antialias: true,
      premultipliedAlpha: true,
    });
    this.renderer.autoClear = false;
    this.renderer.setClearColor(0x000000, 0);

    this.backdrop = new FullScreenQuad(
      mat(FULL_VERT, BACKDROP_FRAG, {
        uBg: { value: new Vector3() },
        uCol: { value: [0, 1, 2].map(() => new Vector4()) },
        uCenter: { value: [0, 1, 2].map(() => new Vector2()) },
        uSize: { value: [0, 1, 2].map(() => new Vector2(1, 1)) },
      }),
    );
    this.down = new FullScreenQuad(
      mat(FULL_VERT, DOWN_FRAG, {
        tSrc: { value: null },
        uDst: { value: new Vector2() },
      }),
    );
    this.blur = new FullScreenQuad(
      mat(FULL_VERT, BLUR_FRAG, {
        tSrc: { value: null },
        uDst: { value: new Vector2() },
        uDir: { value: new Vector2() },
        uSigma: { value: 1 },
      }),
    );
  }

  private makeQuad(
    frag: string,
    extra: ShaderMaterial["uniforms"],
    erase = false,
  ) {
    const m = mat(RECT_VERT, frag, {
      uRect: { value: new Vector4() },
      uRadius: { value: 0 },
      uRes: { value: new Vector2() },
      ...extra,
    });
    m.transparent = true;
    m.premultipliedAlpha = true;
    if (erase) {
      // dst * (1 - coverage): clears what the glass replaces.
      m.blending = CustomBlending;
      m.blendSrc = ZeroFactor;
      m.blendDst = OneMinusSrcAlphaFactor;
      m.blendSrcAlpha = ZeroFactor;
      m.blendDstAlpha = OneMinusSrcAlphaFactor;
    }
    const q = new Mesh(this.geometry, m);
    q.frustumCulled = false;
    this.composite.add(q);
    return q;
  }

  /** Size the canvas and the targets. CSS pixels in. */
  resize(cssW: number, cssH: number) {
    this.dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.cssW = Math.max(1, cssW);
    this.cssH = Math.max(1, cssH);
    this.renderer.setPixelRatio(this.dpr);
    this.renderer.setSize(this.cssW, this.cssH, false);
    this.w = Math.max(1, Math.round(this.cssW * this.dpr));
    this.h = Math.max(1, Math.round(this.cssH * this.dpr));
    this.disposeTargets();
    const q = (n: number) => [Math.ceil(this.w / n), Math.ceil(this.h / n)];
    this.rtScene = target(this.w, this.h);
    this.rtHalf = target(q(2)[0], q(2)[1]);
    this.rtQuarter = target(q(4)[0], q(4)[1]);
    this.rtBlur = target(q(4)[0], q(4)[1]);
    this.rtTmp = target(q(4)[0], q(4)[1]);
  }

  /** Device-pixel rectangle (origin bottom left) of a CSS rectangle. */
  private px(x: number, y: number, w: number, h: number): Vector4 {
    return new Vector4(
      x * this.dpr,
      (this.cssH - y - h) * this.dpr,
      w * this.dpr,
      h * this.dpr,
    );
  }

  private run(q: FullScreenQuad, to: WebGLRenderTarget) {
    this.renderer.setRenderTarget(to);
    q.render(this.renderer);
  }

  render(inp: FrameInput) {
    const { tokens: tk, rects } = inp;
    const r = this.renderer;
    const solid = tk.solid;
    // The field of the backdrop: the box that holds every panel, or the whole
    // window when no panel is shown.
    const field = this.fieldOf(rects);

    // 1. Our backdrop, over the whole window (the blur reads past the
    // panel's edge), into the scene target. Not under a solid glass.
    if (!solid) {
      this.drawBackdrop(field, tk, inp.time);
      // 2. Its blur, for the glass of the panels.
      if (rects.length > 0) this.blurInto(this.rtScene.texture, tk);
    }

    // 3. To the screen: clear, the backdrop clipped to each panel (or the
    // whole window), then the glass of each panel over it.
    r.setRenderTarget(null);
    r.setViewport(0, 0, this.cssW, this.cssH);
    r.setScissorTest(false);
    r.clear();
    for (const m of this.composite.children) m.visible = false;
    const res = new Vector2(this.w, this.h);
    const place = (m: Mesh, rect: Vector4, radius: number) => {
      const u = (m.material as ShaderMaterial).uniforms;
      u.uRect.value = rect;
      u.uRadius.value = radius * this.dpr;
      u.uRes.value = res;
      m.visible = true;
    };

    const boxes: readonly Pick<
      GlassRect,
      "x" | "y" | "width" | "height" | "radius"
    >[] =
      rects.length > 0
        ? rects
        : [{ x: 0, y: 0, width: this.cssW, height: this.cssH, radius: 0 }];
    if (!solid) {
      boxes.forEach((b, i) => {
        const blit = this.blits[i] ?? this.newBlit(i);
        (blit.material as ShaderMaterial).uniforms.tScene.value =
          this.rtScene.texture;
        place(blit, this.px(b.x, b.y, b.width, b.height), b.radius);
      });
    }
    if (rects.length > 0) {
      const tint: Rgba = solid ? tk.glassSolid : tk.glassThick;
      rects.forEach((b, i) => {
        const [q, e] = this.glassPair(i);
        const u = (q.material as ShaderMaterial).uniforms;
        u.tBlur.value = this.rtBlur.texture;
        u.uSat.value = tk.saturate;
        u.uBlur.value = solid ? 0 : 1;
        (u.uTint.value as Vector4).set(tint[0], tint[1], tint[2], tint[3]);
        const box = this.px(b.x, b.y, b.width, b.height);
        place(q, box, b.radius);
        // The glass replaces the pixels under it; a tint alone lies over.
        if (!solid) place(e, box, b.radius);
      });
    }
    r.render(this.composite, this.camera);
  }

  private fieldOf(rects: readonly GlassRect[]) {
    if (rects.length === 0)
      return { x: 0, y: 0, width: this.cssW, height: this.cssH };
    const x0 = Math.min(...rects.map((b) => b.x));
    const y0 = Math.min(...rects.map((b) => b.y));
    const x1 = Math.max(...rects.map((b) => b.x + b.width));
    const y1 = Math.max(...rects.map((b) => b.y + b.height));
    return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
  }

  private drawBackdrop(
    f: { x: number; y: number; width: number; height: number },
    tk: GlassTokens,
    time: number,
  ) {
    const bu = (this.backdrop.material as ShaderMaterial).uniforms;
    bu.uBg.value = new Vector3(tk.bg[0], tk.bg[1], tk.bg[2]);
    // Blob a and b take --backdrop-1, blob c --backdrop-2.
    const alpha = [tk.backdrop1, tk.backdrop1, tk.backdrop2];
    const cols: Rgba[] = [tk.backdropA, tk.accent2, tk.backdropA];
    BLOBS.forEach((b, i) => {
      const u = drift(time, b.dur);
      const bw = b.r[0] * 2 * f.width;
      const bh = b.r[1] * 2 * f.height;
      const s = 1 + (b.s - 1) * u;
      const cx = f.x + (b.c[0] + b.to[0] * u * b.r[0] * 2) * f.width;
      const cy = f.y + (b.c[1] + b.to[1] * u * b.r[1] * 2) * f.height;
      const [cr, cg, cb, ca] = cols[i];
      (bu.uCol.value[i] as Vector4).set(cr, cg, cb, alpha[i] * ca);
      (bu.uCenter.value[i] as Vector2).set(
        cx * this.dpr,
        (this.cssH - cy) * this.dpr,
      );
      (bu.uSize.value[i] as Vector2).set(
        (bw / 2) * s * this.dpr,
        (bh / 2) * s * this.dpr,
      );
    });
    this.run(this.backdrop, this.rtScene);
  }

  // Draw order in the one composite pass: the backdrop clips (0), then for
  // each panel its eraser and its glass.
  private newBlit(i: number) {
    const m = this.makeQuad(BLIT_FRAG, { tScene: { value: null } });
    m.renderOrder = 0;
    this.blits[i] = m;
    return m;
  }

  private glassPair(i: number): [Mesh, Mesh] {
    let q = this.quads[i];
    let e = this.erasers[i];
    if (!q || !e) {
      q = this.makeQuad(GLASS_FRAG, {
        tBlur: { value: null },
        uTint: { value: new Vector4() },
        uSat: { value: 1 },
        uBlur: { value: 0 },
      });
      e = this.makeQuad(ERASE_FRAG, {}, true);
      e.renderOrder = 2 * i + 1;
      q.renderOrder = 2 * i + 2;
      this.quads[i] = q;
      this.erasers[i] = e;
    }
    return [q, e];
  }

  /** Halve twice, then a Gaussian in two passes, into `rtBlur`. */
  private blurInto(src: Texture, tk: GlassTokens) {
    const dst = (t: WebGLRenderTarget) => new Vector2(t.width, t.height);
    const du = (this.down.material as ShaderMaterial).uniforms;
    du.tSrc.value = src;
    du.uDst.value = dst(this.rtHalf);
    this.run(this.down, this.rtHalf);
    du.tSrc.value = this.rtHalf.texture;
    du.uDst.value = dst(this.rtQuarter);
    this.run(this.down, this.rtQuarter);
    const bu = (this.blur.material as ShaderMaterial).uniforms;
    bu.uDst.value = dst(this.rtBlur);
    bu.uSigma.value = Math.max(0.01, (tk.blur * this.dpr * BLUR_MATCH) / 4);
    bu.tSrc.value = this.rtQuarter.texture;
    bu.uDir.value = new Vector2(1, 0);
    this.run(this.blur, this.rtTmp);
    bu.tSrc.value = this.rtTmp.texture;
    bu.uDir.value = new Vector2(0, 1);
    this.run(this.blur, this.rtBlur);
  }

  private disposeTargets() {
    for (const t of [
      this.rtScene,
      this.rtHalf,
      this.rtQuarter,
      this.rtBlur,
      this.rtTmp,
    ])
      t.dispose();
  }

  /** Free the GPU objects. `forceLoss: false` keeps the canvas's context alive. */
  dispose(forceLoss = true) {
    this.disposeTargets();
    this.geometry.dispose();
    this.renderer.dispose();
    if (forceLoss) this.renderer.forceContextLoss();
  }
}
