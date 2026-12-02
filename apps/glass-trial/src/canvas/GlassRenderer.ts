import {
  Camera,
  CustomBlending,
  FramebufferTexture,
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
import type { FigureStage } from "../figure/stage";
import type { GlassRect } from "../glass/registry";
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
  /** The figure's stage and the slot (CSS px) it stands in, if shown. */
  figure: { stage: FigureStage; slot: DOMRect } | null;
  /** Debug: draw sharp stripes into the backdrop. */
  test: boolean;
}

// The three blobs of src/backdrop/backdrop.css: the centre and half sizes as
// fractions of the field, how far each drifts (fractions of its own size),
// its scale at the far end, and the length of one way (seconds).
const BLOBS = [
  { c: [0.2, 0.2], r: [0.4, 0.55], to: [0.4, 0.3], s: 1.15, dur: 38 },
  { c: [0.845, 0.25], r: [0.375, 0.5], to: [-0.45, 0.4], s: 0.9, dur: 46 },
  { c: [0.525, 1.1], r: [0.475, 0.45], to: [-0.3, -0.25], s: 1.2, dur: 52 },
] as const;

// WebKit's backdrop-filter: blur(16px) looks like a Gaussian of about 10 px
// on the owner's machine (his screenshot), so the canvas uses 0.6 of the token.
const BLUR_MATCH = 0.6;

/** ease-in-out, alternate: 0 -> 1 -> 0 over twice `dur`. */
function drift(t: number, dur: number): number {
  const x = (t / dur) % 2;
  const p = x < 1 ? x : 2 - x;
  // cubic-bezier(.42, 0, .58, 1) is close to smootherstep.
  return p * p * p * (p * (p * 6 - 15) + 10);
}

function mat(vert: string, frag: string, uniforms: ShaderMaterial["uniforms"]) {
  const m = new ShaderMaterial({
    vertexShader: vert,
    fragmentShader: frag,
    uniforms,
    depthTest: false,
    depthWrite: false,
  });
  return m;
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
 * One canvas: our backdrop, the panel's glass, the figure, then the glass of
 * menus and bars, which blurs everything drawn before it.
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
  /** A copy of the screen, for the blur under menu and bar glass. */
  private shot: FramebufferTexture | null = null;
  private readonly backdrop: FullScreenQuad;
  private readonly down: FullScreenQuad;
  private readonly blur: FullScreenQuad;
  private readonly composite = new Scene();
  private readonly camera = new Camera();
  private readonly blit: Mesh;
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
        uTest: { value: 0 },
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
    this.blit = this.makeQuad(BLIT_FRAG, { tScene: { value: null } });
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
    for (const t of [
      this.rtScene,
      this.rtHalf,
      this.rtQuarter,
      this.rtBlur,
      this.rtTmp,
    ])
      t.dispose();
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
    // The field of the backdrop: the test page's stage, else the launcher's
    // panel. With a stage, every glass is drawn after the figure.
    const hasStage = rects.some((x) => x.kind === "stage");
    const panel = hasStage
      ? rects.find((x) => x.kind === "stage")
      : rects.find((x) => x.kind === "panel");
    const solid = tk.level === "solid";
    const showBackdrop = !tk.seeThrough && !!panel;
    // The panel blurs our backdrop; with none (see-through) it draws its
    // tint alone. Glass over the figure blurs the screen copy, backdrop or not.
    const panelBlur = showBackdrop && !solid;

    // 1. Our backdrop, over the whole window (the blur reads past the
    // panel's edge), into the scene target. Nothing in see-through.
    if (showBackdrop) {
      const f = panel as GlassRect; // the field is the launcher panel's box
      const bu = (this.backdrop.material as ShaderMaterial).uniforms;
      bu.uBg.value = new Vector3(tk.bg[0], tk.bg[1], tk.bg[2]);
      bu.uTest.value = inp.test ? 1 : 0;
      // As backdrop.css: blob a and b use --backdrop-1, blob c --backdrop-2.
      const alpha = [tk.backdrop1, tk.backdrop1, tk.backdrop2];
      const cols: Rgba[] = [tk.backdropA, tk.accent2, tk.backdropA];
      BLOBS.forEach((b, i) => {
        const u = drift(inp.time, b.dur);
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

    // 2. The blur of the backdrop, for the glass of the panel (not on the
    // test page: all its glass blurs the screen copy below).
    if (panelBlur && !hasStage) this.blurInto(this.rtScene.texture, tk);

    // 3. To the screen: clear, the backdrop, the panel's glass, the figure.
    // Then the glass that floats above them (menu, bar), over a second
    // blur of what has been drawn, when there is any such glass.
    r.setRenderTarget(null);
    r.setViewport(0, 0, this.cssW, this.cssH);
    r.setScissorTest(false);
    r.clear();

    const res = new Vector2(this.w, this.h);
    let used = 0;
    const place = (m: Mesh, rect: Vector4, radius: number) => {
      const u = (m.material as ShaderMaterial).uniforms;
      u.uRect.value = rect;
      u.uRadius.value = radius * this.dpr;
      u.uRes.value = res;
      m.visible = true;
    };
    for (const q of this.composite.children) q.visible = false;

    if (showBackdrop && panel) {
      const u = (this.blit.material as ShaderMaterial).uniforms;
      u.tScene.value = this.rtScene.texture;
      place(
        this.blit,
        this.px(panel.x, panel.y, panel.width, panel.height),
        panel.radius,
      );
    }
    const above = (k: GlassRect["kind"]) =>
      k === "menu" || k === "bar" || (hasStage && k === "panel");
    const glassQuads: { q: Mesh; e: Mesh; above: boolean }[] = [];
    // The second blur is only worth its cost where glass covers the figure.
    // A menu over the list gets the thicker tint alone. On the test page all
    // glass is on the backdrop or the figure, so all of it blurs.
    const slot = inp.figure?.slot;
    let aboveFigure = hasStage;
    for (const rect of rects) {
      if (rect.kind === "stage") continue;
      if (
        slot &&
        above(rect.kind) &&
        rect.x < slot.x + slot.width &&
        rect.x + rect.width > slot.x &&
        rect.y < slot.y + slot.height &&
        rect.y + rect.height > slot.y
      )
        aboveFigure = true;
      let q = this.quads[used];
      let e = this.erasers[used];
      if (!q) {
        q = this.makeQuad(GLASS_FRAG, {
          tBlur: { value: null },
          uTint: { value: new Vector4() },
          uSat: { value: 1 },
          uBlur: { value: 0 },
        });
        e = this.makeQuad(ERASE_FRAG, {}, true);
        q.renderOrder = 2 * this.quads.length + 2;
        e.renderOrder = q.renderOrder - 1;
        this.quads.push(q);
        this.erasers.push(e);
      }
      used++;
      const u = (q.material as ShaderMaterial).uniforms;
      u.tBlur.value = this.rtBlur.texture;
      u.uSat.value = tk.saturate;
      u.uBlur.value = panelBlur ? 1 : 0;
      let tint: Rgba = [0, 0, 0, 0];
      if (rect.kind === "panel")
        tint = tk.thin && !hasStage ? tk.glass : tk.glassThick;
      else if (rect.kind === "bar") tint = tk.glass;
      // A menu: the DOM paints its (thicker) tint; no blur of the list. On
      // the test page nothing is under it but the canvas, so it draws its own.
      else if (rect.kind === "menu" && hasStage) tint = tk.glassThick;
      (u.uTint.value as Vector4).set(tint[0], tint[1], tint[2], tint[3]);
      const box = this.px(rect.x, rect.y, rect.width, rect.height);
      place(q, box, rect.radius);
      place(e, box, rect.radius);
      glassQuads.push({ q, e, above: above(rect.kind) });
      q.visible = false; // drawn in its own pass below
      e.visible = false;
    }
    const pass = (which: boolean) => {
      for (const g of glassQuads) {
        g.q.visible = g.above === which;
        // Glass that blurs REPLACES the pixels under it (premultiplied, the
        // blur's own alpha lets the desktop through); a tint alone lies over.
        g.e.visible =
          g.q.visible &&
          (g.q.material as ShaderMaterial).uniforms.uBlur.value > 0;
      }
      this.blit.visible = which ? false : this.blit.visible;
      r.render(this.composite, this.camera);
    };

    // The backdrop picture and the panel's glass.
    pass(false);

    // The figure on top of them, crisp, in its slot.
    const f = inp.figure;
    if (f && f.slot.width > 8 && f.slot.height > 8) {
      const { x, y, width, height } = f.slot;
      const vy = this.cssH - y - height;
      r.clearDepth();
      r.setViewport(x, vy, width, height);
      r.setScissor(x, vy, width, height);
      r.setScissorTest(true);
      f.stage.setAspect(width / height);
      r.render(f.stage.scene, f.stage.camera);
      r.setScissorTest(false);
      r.setViewport(0, 0, this.cssW, this.cssH);
    }

    // Menu and bar glass: blur what is on the screen now, then draw them.
    if (glassQuads.some((g) => g.above)) {
      // Without the second blur these draw their tint alone, so the panel
      // under them still shows.
      for (const g of glassQuads) {
        if (g.above)
          (g.q.material as ShaderMaterial).uniforms.uBlur.value =
            !solid && aboveFigure ? 1 : 0;
      }
      if (!solid && aboveFigure) {
        if (
          !this.shot ||
          this.shot.image.width !== this.w ||
          this.shot.image.height !== this.h
        ) {
          this.shot?.dispose();
          this.shot = new FramebufferTexture(this.w, this.h);
          this.shot.minFilter = LinearFilter;
          this.shot.magFilter = LinearFilter;
        }
        r.copyFramebufferToTexture(this.shot, new Vector2(0, 0));
        this.blurInto(this.shot, tk);
        r.setRenderTarget(null);
        r.setViewport(0, 0, this.cssW, this.cssH);
      }
      pass(true);
    }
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

  dispose() {
    for (const t of [
      this.rtScene,
      this.rtHalf,
      this.rtQuarter,
      this.rtBlur,
      this.rtTmp,
    ])
      t.dispose();
    this.shot?.dispose();
    this.geometry.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }
}
