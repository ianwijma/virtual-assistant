// GLSL for the canvas form of the glass. Everything is in sRGB values, as CSS
// computes it, and in device pixels with gl_FragCoord (origin bottom left).

/** A rectangle (uRect, device pixels) drawn as a quad, padded by 2 px. */
export const RECT_VERT = /* glsl */ `
uniform vec4 uRect;
uniform vec2 uRes;
void main() {
  vec2 px = uRect.xy - 2.0 + (position.xy * 0.5 + 0.5) * (uRect.zw + 4.0);
  gl_Position = vec4(px / uRes * 2.0 - 1.0, 0.0, 1.0);
}`;

export const FULL_VERT = /* glsl */ `
void main() { gl_Position = vec4(position.xy, 0.0, 1.0); }`;

const SDF = /* glsl */ `
uniform vec4 uRect;
uniform float uRadius;
float coverage() {
  vec2 half_ = uRect.zw * 0.5;
  vec2 q = abs(gl_FragCoord.xy - (uRect.xy + half_)) - (half_ - uRadius);
  float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - uRadius;
  return clamp(0.5 - d, 0.0, 1.0);
}
float dither() {
  return (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
}`;

/** Our backdrop: the colour field of src/backdrop, three drifting blobs. */
export const BACKDROP_FRAG = /* glsl */ `
uniform vec3 uBg;
uniform vec4 uCol[3];
uniform vec2 uCenter[3];
uniform vec2 uSize[3];
uniform float uTest;
void main() {
  vec3 col = uBg;
  for (int i = 0; i < 3; i++) {
    float t = length((gl_FragCoord.xy - uCenter[i]) / uSize[i]);
    float a = uCol[i].a * max(0.0, 1.0 - t);
    col = mix(col, uCol[i].rgb, a);
  }
  // Debug stripes (window.__blurTest): something sharp to blur.
  if (uTest > 0.5) {
    float s = step(0.5, fract(gl_FragCoord.x / 24.0)) * step(0.5, fract(gl_FragCoord.y / 24.0));
    col = mix(col, vec3(s), 0.8);
  }
  gl_FragColor = vec4(col, 1.0);
}`;

/** The backdrop texture, clipped to its rounded rectangle. */
export const BLIT_FRAG = /* glsl */ `
uniform sampler2D tScene;
uniform vec2 uRes;
${SDF}
void main() {
  float cov = coverage();
  vec3 c = texture2D(tScene, gl_FragCoord.xy / uRes).rgb + dither();
  gl_FragColor = vec4(c * cov, cov);
}`;

/** Half the size: four taps around each target texel (a small tent). */
export const DOWN_FRAG = /* glsl */ `
uniform sampler2D tSrc;
uniform vec2 uDst; // size of the target in pixels
void main() {
  vec2 uv = gl_FragCoord.xy / uDst;
  vec2 o = 0.5 / (uDst * 2.0);
  vec4 c = texture2D(tSrc, uv + vec2(-o.x, -o.y))
         + texture2D(tSrc, uv + vec2( o.x, -o.y))
         + texture2D(tSrc, uv + vec2(-o.x,  o.y))
         + texture2D(tSrc, uv + vec2( o.x,  o.y));
  gl_FragColor = c * 0.25;
}`;

/** One direction of a Gaussian: 25 taps, spread wider when sigma is large. */
export const BLUR_FRAG = /* glsl */ `
uniform sampler2D tSrc;
uniform vec2 uDst; // size of the target in pixels
uniform vec2 uDir; // (1, 0) or (0, 1)
uniform float uSigma; // in texels of the target
void main() {
  vec2 uv = gl_FragCoord.xy / uDst;
  float stride = max(1.0, uSigma / 4.0);
  vec4 sum = vec4(0.0);
  float wsum = 0.0;
  for (int i = -12; i <= 12; i++) {
    float x = float(i) * stride;
    float w = exp(-0.5 * x * x / (uSigma * uSigma));
    sum += w * texture2D(tSrc, uv + uDir * x / uDst);
    wsum += w;
  }
  gl_FragColor = sum / wsum;
}`;

/**
 * Clears what is under a glass rectangle, by its edge coverage, before the
 * glass is drawn: blend (0, 1 - src alpha). The glass then REPLACES the
 * pixels (as CSS backdrop-filter does) instead of lying over them.
 */
export const ERASE_FRAG = /* glsl */ `
${SDF}
void main() { gl_FragColor = vec4(0.0, 0.0, 0.0, coverage()); }`;

/**
 * One glass surface: the blurred backdrop under it (saturated), the neutral
 * tint over it, cut to the rounded rectangle. uBlur 0 draws the tint alone
 * (see-through, solid); a tint of alpha 0 draws only the blurred backdrop
 * (the menu, whose tint the DOM paints so that it hides the list).
 */
export const GLASS_FRAG = /* glsl */ `
uniform sampler2D tBlur;
uniform vec2 uRes;
uniform vec4 uTint; // rgb not premultiplied
uniform float uSat;
uniform float uBlur;
${SDF}
void main() {
  float cov = coverage();
  // The blurred picture is premultiplied: where nothing is drawn (the
  // desktop shows through) its alpha is below 1.
  vec4 bp = texture2D(tBlur, gl_FragCoord.xy / uRes);
  vec3 b = bp.rgb;
  float l = dot(b, vec3(0.2126, 0.7152, 0.0722));
  b = clamp(mix(vec3(l), b, uSat), 0.0, bp.a);
  float under = uBlur;
  vec3 rgb = uTint.rgb * uTint.a + b * under * (1.0 - uTint.a);
  float a = uTint.a + under * bp.a * (1.0 - uTint.a);
  rgb += dither() * a;
  gl_FragColor = vec4(rgb, a) * cov;
}`;
