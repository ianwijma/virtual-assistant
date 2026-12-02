// Reads the resolved values of the design tokens for the WebGL layer.
// light-dark() and color-mix() are not resolved in a custom property's own
// value, so each token is put on a hidden element and read back as a computed
// colour or length.

export type Rgba = [number, number, number, number];

export interface GlassTokens {
  dark: boolean;
  level: "clear" | "thick" | "solid";
  seeThrough: boolean;
  /** The "Thin" look: the launcher's panel takes the thin tint. */
  thin: boolean;
  bg: Rgba;
  backdropA: Rgba;
  accent2: Rgba;
  backdrop1: number;
  backdrop2: number;
  glass: Rgba;
  glassThick: Rgba;
  glassSolid: Rgba;
  /** Blur radius in CSS pixels, and the saturation factor. */
  blur: number;
  saturate: number;
}

const COLOURS = {
  bg: "--bg",
  backdropA: "--backdrop-a",
  accent2: "--accent-2",
  glass: "--glass",
  glassThick: "--glass-thick",
  glassSolid: "--glass-solid",
} as const;
const NUMBERS = {
  blur: "--glass-blur",
  saturate: "--glass-saturate",
  backdrop1: "--backdrop-1",
  backdrop2: "--backdrop-2",
} as const;

/** "rgb(1 2 3 / .5)", "rgba(1, 2, 3, .5)" or "color(srgb .1 .2 .3 / .5)". */
export function parseColour(s: string): Rgba {
  const m = /^(rgba?|color)\((.*)\)$/.exec(s.trim());
  if (!m) return [0, 0, 0, 1];
  const body = m[2].replace(/^srgb\s+/, "");
  const [chan, alpha] = body.split("/");
  const n = chan
    .replace(/,/g, " ")
    .trim()
    .split(/\s+/)
    .map((v) => Number.parseFloat(v));
  const scale = m[1] === "color" ? 1 : 1 / 255;
  let a = 1;
  if (alpha !== undefined) a = pct(alpha);
  else if (n.length > 3) a = n[3];
  return [n[0] * scale, n[1] * scale, n[2] * scale, a];
}
function pct(v: string): number {
  const t = v.trim();
  return t.endsWith("%") ? Number.parseFloat(t) / 100 : Number.parseFloat(t);
}

export function readTokens(): GlassTokens {
  const root = document.documentElement;
  const wrap = document.createElement("div");
  wrap.setAttribute("aria-hidden", "true");
  wrap.style.cssText =
    "position:absolute;left:-9999px;top:0;width:100px;visibility:hidden;pointer-events:none";
  const col: Record<string, HTMLElement> = {};
  const num: Record<string, HTMLElement> = {};
  for (const [k, v] of Object.entries(COLOURS)) {
    const el = document.createElement("i");
    el.style.color = `var(${v})`;
    wrap.append(el);
    col[k] = el;
  }
  for (const [k, v] of Object.entries(NUMBERS)) {
    const el = document.createElement("i");
    el.style.cssText = `display:block;height:1px;width:var(${v})`;
    wrap.append(el);
    num[k] = el;
  }
  document.body.append(wrap);
  const c = (k: string) => parseColour(getComputedStyle(col[k]).color);
  // A length or a percentage of the 100 px wrapper: percentages read as pixels.
  const n = (k: string) => Number.parseFloat(getComputedStyle(num[k]).width);
  const cl = root.classList;
  const t: GlassTokens = {
    dark: cl.contains("dark"),
    level: cl.contains("level-solid")
      ? "solid"
      : cl.contains("level-thick")
        ? "thick"
        : "clear",
    seeThrough: cl.contains("see-through"),
    thin: cl.contains("look-thin"),
    bg: c("bg"),
    backdropA: c("backdropA"),
    accent2: c("accent2"),
    glass: c("glass"),
    glassThick: c("glassThick"),
    glassSolid: c("glassSolid"),
    blur: n("blur"),
    saturate: n("saturate") / 100,
    backdrop1: n("backdrop1") / 100,
    backdrop2: n("backdrop2") / 100,
  };
  wrap.remove();
  return t;
}
