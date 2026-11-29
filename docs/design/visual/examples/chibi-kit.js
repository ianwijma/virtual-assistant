/*
  A small kit that builds chibi figures from simple three-dimensional parts,
  for the character boards. It needs three.js (loaded by the board).
  It is a sketching tool for choosing a style and a design, not the product's
  renderer. Nothing here is decided. See ../assistant-visuals.md.

  Chibi.mount(canvas, { design, variant, accessory, style, colors, yaw, focus, face, prop, pose })
  The returned tile has set({ ... }) and resize(); pitch, zoom, fxScale and maxPx are for the viewer.
*/
(function () {
'use strict';
var T = THREE;
var PI = Math.PI;

/* ---------- one renderer for every tile ---------- */
var renderer = null, envTex = null, tiles = [], maxW = 0, maxH = 0;

function getRenderer() {
  if (renderer) return renderer;
  renderer = new T.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
  renderer.setPixelRatio(1);
  renderer.setClearColor(0x000000, 0);
  renderer.setScissorTest(true);
  var s = new T.Scene();
  var geo = new T.SphereGeometry(20, 32, 16);
  var p = geo.attributes.position, c = [];
  for (var i = 0; i < p.count; i++) {
    var t = (p.getY(i) / 20 + 1) / 2;
    c.push(0.38 + 0.62 * t, 0.42 + 0.58 * t, 0.5 + 0.5 * t);
  }
  geo.setAttribute('color', new T.Float32BufferAttribute(c, 3));
  s.add(new T.Mesh(geo, new T.MeshBasicMaterial({ vertexColors: true, side: T.BackSide })));
  var panel = function (x, y, z, w, h, v) {
    var m = new T.Mesh(new T.PlaneGeometry(w, h), new T.MeshBasicMaterial({ color: new T.Color(v, v, v), side: T.DoubleSide }));
    m.position.set(x, y, z); m.lookAt(0, 0, 0); s.add(m);
  };
  panel(-9, 11, 9, 9, 9, 6); panel(10, 4, 6, 4, 8, 2.5); panel(0, 6, -12, 14, 5, 2);
  envTex = new T.PMREMGenerator(renderer).fromScene(s, 0.03).texture;
  return renderer;
}

/* ---------- textures ---------- */
var noiseTex = null, toonTex = null, shadowTex = null;
function getNoise() {
  if (noiseTex) return noiseTex;
  var cv = document.createElement('canvas'); cv.width = cv.height = 256;
  var x = cv.getContext('2d'), d = x.createImageData(256, 256);
  for (var i = 0; i < d.data.length; i += 4) { var v = 110 + Math.random() * 145; d.data[i] = d.data[i + 1] = d.data[i + 2] = v; d.data[i + 3] = 255; }
  x.putImageData(d, 0, 0);
  noiseTex = new T.CanvasTexture(cv); noiseTex.wrapS = noiseTex.wrapT = T.RepeatWrapping; noiseTex.repeat.set(6, 4);
  return noiseTex;
}
function getToon() {
  if (toonTex) return toonTex;
  toonTex = new T.DataTexture(new Uint8Array([120, 120, 120, 255, 205, 205, 205, 255, 255, 255, 255, 255]), 3, 1, T.RGBAFormat);
  toonTex.minFilter = toonTex.magFilter = T.NearestFilter; toonTex.needsUpdate = true;
  return toonTex;
}
function getShadow() {
  if (shadowTex) return shadowTex;
  var cv = document.createElement('canvas'); cv.width = cv.height = 128;
  var x = cv.getContext('2d'), g = x.createRadialGradient(64, 64, 4, 64, 64, 62);
  g.addColorStop(0, 'rgba(10,14,24,.42)'); g.addColorStop(1, 'rgba(10,14,24,0)');
  x.fillStyle = g; x.fillRect(0, 0, 128, 128);
  shadowTex = new T.CanvasTexture(cv);
  return shadowTex;
}

/* ---------- colour ---------- */
function mix(a, b, t) { return new T.Color(a).lerp(new T.Color(b), t); }
var FIXED = { w: 0xF6F7FA, c: 0xFFE9D2, g: 0xC3C9D6, k: 0x2B3040, n: 0xFF9DB5, o: 0xFF9A3D };

/* ---------- styles ---------- */
var STYLES = [
  { id: 'soft', name: 'Soft illustration', note: 'Smooth and friendly with a light edge, like current app illustrations.' },
  { id: 'clay', name: 'Clay', note: 'Matt and hand-made, like a stop-motion figure.' },
  { id: 'vinyl', name: 'Vinyl toy', note: 'Glossy and solid, like a collectable toy.' },
  { id: 'porcelain', name: 'Pastel porcelain', note: 'Pale colours and a hard shine. Calm and tidy.' },
  { id: 'jelly', name: 'Jelly glass', note: 'See-through and glowing. The closest to the glass of the interface.' },
  { id: 'plush', name: 'Plush', note: 'Fuzzy and soft, like a stuffed toy.' },
  { id: 'toon', name: 'Cartoon with ink', note: 'Three tones and a dark outline. Reads as drawn, moves as 3D.' },
  { id: 'flat', name: 'Flat, as if 2D', note: 'No shading at all. What a "make it 2D" filter would give.' },
  { id: 'lowpoly', name: 'Low-poly', note: 'Few, visible faces. The lightest for an old tablet.' },
  { id: 'ink', name: 'Ink brush', note: 'Black brush lines on pale paper with a faint wash of colour, like a Japanese ink painting.' },
  { id: 'hatch', name: 'Comic line', note: 'Flat colours with black outlines, and shadows drawn as pen lines, like a European comic.' },
  { id: 'halftone', name: 'Comic print', note: 'Bold colours with dotted shadows, like a printed comic book.' },
  { id: 'dither', name: 'One-bit', note: 'Only two colours, shaded with tiny dot patterns, like an old black-and-white computer.' },
  { id: 'pixel', name: 'Pixel art', note: 'Chunky pixels and a dark outline, like a sprite from a classic game.' },
  { id: 'retro', name: 'Old console', note: 'Wobbly, low-detail and a little grainy, like a 1990s console game.' },
  { id: 'blocks', name: 'Blocks', note: 'Everything is made of rounded blocks, like a toy-brick world.' },
  { id: 'holo', name: 'Hologram', note: 'A see-through glowing projection with scan lines, like a sci-fi message.' },
  { id: 'neon', name: 'Neon wire', note: 'Glowing lines on a dark shape, like a light sculpture at night.' },
  { id: 'metal', name: 'Polished metal', note: 'Shiny tinted metal, like a chrome toy or a trophy.' },
  { id: 'wood', name: 'Carved wood', note: 'Smooth varnished wood with visible grain, like a hand-carved toy.' },
  { id: 'paper', name: 'Folded paper', note: 'Folded coloured paper with soft creases, like papercraft.' },
  { id: 'sticker', name: 'Sticker', note: 'A flat cut-out with a white border and a small shadow, like a sticker on a page.' },
  { id: 'stone', name: 'Carved stone', note: 'Grey carved stone, like a small statue in a garden.' }
];

/* ---------- style helpers: textures, shader hooks and canvas passes ---------- */
function grey2(a, b) {
  var t = new T.DataTexture(new Uint8Array([a, a, a, 255, b, b, b, 255]), 2, 1, T.RGBAFormat);
  t.minFilter = t.magFilter = T.NearestFilter; t.needsUpdate = true; return t;
}
var texCache = {};
function canvasTex(name, rep, srgb, paint) {
  if (texCache[name]) return texCache[name];
  var cv = document.createElement('canvas'); cv.width = cv.height = 256;
  paint(cv.getContext('2d'));
  var t = new T.CanvasTexture(cv); t.wrapS = t.wrapT = T.RepeatWrapping; t.repeat.set(rep[0], rep[1]);
  if (srgb) t.colorSpace = T.SRGBColorSpace;
  return (texCache[name] = t);
}
/* A high-contrast surround for metal: bright sky, a dark band under the horizon and hard
   light panels, so the figure reads as chrome rather than as glossy plastic. */
var metalEnv = null;
function getMetalEnv() {
  if (metalEnv) return metalEnv;
  var s = new T.Scene(), geo = new T.SphereGeometry(20, 64, 32), p = geo.attributes.position, c = [];
  for (var i = 0; i < p.count; i++) {
    var y = p.getY(i) / 20, v = y > .08 ? .55 + .6 * y : y > -.05 ? .06 : .22 + .1 * (-y);
    c.push(v, v * 1.02, v * 1.08);
  }
  geo.setAttribute('color', new T.Float32BufferAttribute(c, 3));
  s.add(new T.Mesh(geo, new T.MeshBasicMaterial({ vertexColors: true, side: T.BackSide })));
  var panel = function (x, y, z, w, h, v) {
    var m = new T.Mesh(new T.PlaneGeometry(w, h), new T.MeshBasicMaterial({ color: new T.Color(v, v, v), side: T.DoubleSide }));
    m.position.set(x, y, z); m.lookAt(0, 0, 0); s.add(m);
  };
  panel(-8, 9, 10, 4, 10, 9); panel(11, 5, 4, 2.5, 9, 6); panel(0, 4, -13, 16, 2, 4); panel(4, 14, 3, 6, 2, 8);
  metalEnv = new T.PMREMGenerator(getRenderer()).fromScene(s, 0.01).texture;
  return metalEnv;
}
function getInkTex() { return texCache.ink || (texCache.ink = grey2(170, 255)); }
function getToon2() { return texCache.toon2 || (texCache.toon2 = grey2(215, 255)); }
function getWood() {
  return canvasTex('wood', [2, 1], true, function (x) {
    var d = x.createImageData(256, 256), q = 2 * PI / 256, knots = [];
    for (var n = 0; n < 3; n++) knots.push([Math.random() * 256, Math.random() * 256]);
    for (var y = 0; y < 256; y++) for (var i = 0; i < 256; i++) {
      var ring = .5 + .5 * Math.sin(y * 16 * q + 2.4 * Math.sin(i * q) + 1.5 * Math.sin(i * 3 * q + y * 2 * q));
      var v = 196 + 52 * Math.pow(ring, 1.6) + 8 * Math.sin(y * 70 * q + Math.sin(i * 5 * q) * 3);
      knots.forEach(function (k) {
        var dx = Math.abs(i - k[0]), dy = Math.abs(y - k[1]); dx = Math.min(dx, 256 - dx); dy = Math.min(dy, 256 - dy);
        var r = Math.sqrt(dx * dx + dy * dy); if (r < 10) v = Math.min(v, 170 + (v - 170) * r / 10);
      });
      var o = (y * 256 + i) * 4; d.data[o] = d.data[o + 1] = d.data[o + 2] = v; d.data[o + 3] = 255;
    }
    x.putImageData(d, 0, 0);
  });
}
function getPaper() {
  return canvasTex('paper', [2, 2], true, function (x) {
    var d = x.createImageData(256, 256);
    for (var o = 0; o < d.data.length; o += 4) { d.data[o] = d.data[o + 1] = d.data[o + 2] = 230 + Math.random() * 25; d.data[o + 3] = 255; }
    x.putImageData(d, 0, 0);
  });
}
function getStone() {
  return canvasTex('stone', [3, 3], false, function (x) {
    x.fillStyle = '#808080'; x.fillRect(0, 0, 256, 256);
    for (var n = 0; n < 400; n++) {
      var cx = Math.random() * 256, cy = Math.random() * 256, r = 2 + Math.random() * 10, g = 90 + Math.random() * 80 | 0;
      x.fillStyle = 'rgba(' + g + ',' + g + ',' + g + ',.25)';
      for (var a = -1; a <= 1; a++) for (var b = -1; b <= 1; b++) { x.beginPath(); x.arc(cx + a * 256, cy + b * 256, r, 0, PI * 2); x.fill(); }
    }
    var d = x.getImageData(0, 0, 256, 256);
    for (var o = 0; o < d.data.length; o += 4) { var e = (Math.random() - .5) * 36; d.data[o] += e; d.data[o + 1] += e; d.data[o + 2] += e; }
    x.putImageData(d, 0, 0);
  });
}

/* Screen patterns (hatch lines, print dots, scan lines) are sized in render pixels. FXU is how many
   render pixels one pattern pixel takes; it is 1 on the boards and set per tile by fxScale. */
var FXU = { value: 1 };
/* SHADE: rewrite the lit colour. The glsl sees base (linear colour), s (0..1 light) and fc (gl_FragCoord.xy / FXU). */
function SHADE(m, name, glsl, max) {
  m.onBeforeCompile = function (sh) {
    sh.uniforms.uFx = FXU;
    sh.fragmentShader = sh.fragmentShader.replace('void main() {', 'uniform float uFx;\nvoid main() {').replace('#include <opaque_fragment>',
      '{ vec3 base = diffuseColor.rgb; float s = clamp(dot(outgoingLight, vec3(1.)) / max(dot(base, vec3(1.)), 1e-4) / ' + max.toFixed(3) + ', 0., 1.); vec2 fc = gl_FragCoord.xy / uFx;\n' + glsl + '\n}\n#include <opaque_fragment>');
  };
  m.customProgramCacheKey = function () { return 'shade' + name + max; };
  return m;
}
var HATCH_GLSL = 'vec3 ink = vec3(0.07, 0.08, 0.11);\n' +
  'float l1 = step(mod(fc.x + fc.y, 6.0), 1.3) * step(s, 0.5);\n' +
  'float l2 = step(mod(fc.x - fc.y, 6.0), 1.3) * step(s, 0.28);\n' +
  'vec3 c = base * (s > 0.5 ? 1.0 : 0.82);\n' +
  'outgoingLight = mix(c, ink, max(l1, l2) * 0.85);';
var DOTS_GLSL = 'float cell = 7.0;\n' +
  'vec2 r = mat2(0.7071, -0.7071, 0.7071, 0.7071) * fc;\n' +
  'float dist = length(mod(r, cell) - cell * 0.5) / (cell * 0.5);\n' +
  'float k = 1.0 - smoothstep(0.15, 0.75, s);\n' +
  'float dotMask = step(dist, sqrt(k) * 1.15);\n' +
  'vec3 lightC = base * (s > 0.92 ? 1.12 : 1.0);\n' +
  'vec3 shadowC = base * 0.42 + vec3(0.02, 0.0, 0.06);\n' +
  'outgoingLight = mix(lightC, shadowC, dotMask);';
/* retro: snap vertices to a coarse screen grid, like an old console */
function snapVerts(m) {
  m.onBeforeCompile = function (sh) {
    sh.vertexShader = sh.vertexShader.replace('#include <project_vertex>', '#include <project_vertex>\n gl_Position.xy = floor(gl_Position.xy / gl_Position.w * vec2(56., 70.) + .5) / vec2(56., 70.) * gl_Position.w;');
  };
  m.customProgramCacheKey = function () { return 'snap'; };
  return m;
}
function holoMat(col) {
  return new T.ShaderMaterial({
    uniforms: { uCol: { value: mix(col, 0x8CF0FF, .55) }, uFx: FXU },
    transparent: true, depthWrite: false, blending: T.AdditiveBlending,
    vertexShader: 'varying vec3 vN; varying vec3 vV;\nvoid main(){ vec4 mv = modelViewMatrix * vec4(position, 1.0); vV = -mv.xyz; vN = normalize(normalMatrix * normal); gl_Position = projectionMatrix * mv; }',
    fragmentShader: 'uniform vec3 uCol; uniform float uFx; varying vec3 vN; varying vec3 vV;\nvoid main(){ float f = pow(1.0 - abs(dot(normalize(vN), normalize(vV))), 2.0);\n float scan = 0.6 + 0.4 * step(0.5, fract(gl_FragCoord.y / uFx / 4.0));\n gl_FragColor = vec4(uCol * (0.35 + 1.4 * f) * scan, (0.16 + 0.75 * f) * scan);\n #include <colorspace_fragment>\n}'
  });
}
/* Texture coordinates from the part's own shape (round the vertical axis, and up), so parts
   without texture coordinates (tubes, sheets, patches) still show grain or grit. */
function shapeUv(m, su, sv) {
  m.onBeforeCompile = function (sh) {
    sh.vertexShader = sh.vertexShader.replace('void main() {', 'varying vec3 vShapeP;\nvoid main() {\n vShapeP = position;');
    sh.fragmentShader = sh.fragmentShader
      .replace('#include <uv_pars_fragment>', '#include <uv_pars_fragment>\nvarying vec3 vShapeP;\nvec2 shUv;\n#define vMapUv shUv\n#define vBumpMapUv shUv')
      .replace('void main() {', 'void main() {\n shUv = vec2(atan(vShapeP.x, vShapeP.z) / 3.1416 * ' + su.toFixed(2) + ', vShapeP.y * ' + sv.toFixed(2) + ');');
  };
  m.customProgramCacheKey = function () { return 'shapeUv' + su + sv; };
  return m;
}
function hidden() { return new T.MeshBasicMaterial({ visible: false }); }
function additive(m) { m.blending = T.AdditiveBlending; m.transparent = true; m.depthWrite = false; return m; }

/* Canvas passes run on the tile's 2D canvas after the figure is copied in. Patterns are
   anchored to the canvas, not the figure. Two shared work canvases. */
var workCv = null, workX = null, glowCv = null, glowX = null;
function work(w, h) {
  if (!workCv) { workCv = document.createElement('canvas'); workX = workCv.getContext('2d', { willReadFrequently: true }); }
  if (workCv.width < w || workCv.height < h) { workCv.width = Math.max(workCv.width, w); workCv.height = Math.max(workCv.height, h); }
  return workX;
}
function glow(w, h) {
  if (!glowCv) { glowCv = document.createElement('canvas'); glowX = glowCv.getContext('2d'); }
  if (glowCv.width < w || glowCv.height < h) { glowCv.width = Math.max(glowCv.width, w); glowCv.height = Math.max(glowCv.height, h); }
  glowX.clearRect(0, 0, w + 4, h + 4);
  return glowX;
}
var BAYER4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
function pixelPass(ctx, w, h, pxCss, dpr, fn) {
  var px = Math.max(1, Math.round(pxCss * dpr)), sw = Math.ceil(w / px), sh = Math.ceil(h / px);
  var x = work(sw, sh);
  x.clearRect(0, 0, sw, sh); x.imageSmoothingEnabled = true;
  x.drawImage(ctx.canvas, 0, 0, sw * px, sh * px, 0, 0, sw, sh);
  var img = x.getImageData(0, 0, sw, sh);
  fn(img.data, sw, sh);
  x.putImageData(img, 0, 0);
  ctx.clearRect(0, 0, w, h); ctx.imageSmoothingEnabled = false;
  ctx.drawImage(workCv, 0, 0, sw, sh, 0, 0, sw * px, sh * px);
  ctx.imageSmoothingEnabled = true;
}
function bloomPass(ctx, w, h) {
  var a = Math.ceil(w / 4), b = Math.ceil(h / 4), a2 = Math.ceil(w / 8), b2 = Math.ceil(h / 8), g = glow(a, b + b2 + 4);
  g.imageSmoothingEnabled = true;
  g.drawImage(ctx.canvas, 0, 0, w, h, 0, 0, a, b);
  g.drawImage(glowCv, 0, 0, a, b, 0, b + 3, a2, b2);
  ctx.save(); ctx.globalCompositeOperation = 'lighter';
  ctx.globalAlpha = .7; ctx.drawImage(glowCv, 0, 0, a, b, 0, 0, w, h);
  ctx.globalAlpha = .5; ctx.drawImage(glowCv, 0, b + 3, a2, b2, 0, 0, w, h);
  ctx.restore();
}
function dropShadowPass(ctx, w, h, dpr) {
  var g = glow(w, h);
  g.drawImage(ctx.canvas, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.save(); ctx.shadowColor = 'rgba(10,14,24,.38)'; ctx.shadowOffsetY = 4 * dpr; ctx.shadowBlur = 3 * dpr;
  ctx.drawImage(glowCv, 0, 0, w, h, 0, 0, w, h); ctx.restore();
}
/* sticker: a solid white border round the whole silhouette, then the small drop shadow */
var borderCv = null, borderX = null;
function stickerPass(ctx, w, h, dpr) {
  if (!borderCv) { borderCv = document.createElement('canvas'); borderX = borderCv.getContext('2d'); }
  if (borderCv.width < w || borderCv.height < h) { borderCv.width = Math.max(borderCv.width, w); borderCv.height = Math.max(borderCv.height, h); }
  var g = glow(w, h), r = 3.5 * dpr, i;
  g.drawImage(ctx.canvas, 0, 0);
  g.globalCompositeOperation = 'source-in'; g.fillStyle = '#fff'; g.fillRect(0, 0, w, h); g.globalCompositeOperation = 'source-over';
  borderX.clearRect(0, 0, w, h);
  for (i = 0; i < 8; i++) { var a = i / 8 * PI * 2; borderX.drawImage(glowCv, 0, 0, w, h, Math.cos(a) * r, Math.sin(a) * r, w, h); }
  borderX.drawImage(ctx.canvas, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.save(); ctx.shadowColor = 'rgba(10,14,24,.38)'; ctx.shadowOffsetY = 3 * dpr; ctx.shadowBlur = 3 * dpr;
  ctx.drawImage(borderCv, 0, 0, w, h, 0, 0, w, h); ctx.restore();
}
var grainCv = null;
function grainPass(ctx, w, h, a) {
  if (!grainCv) {
    grainCv = document.createElement('canvas'); grainCv.width = grainCv.height = 128;
    var x = grainCv.getContext('2d'), d = x.createImageData(128, 128);
    for (var o = 0; o < d.data.length; o += 4) { d.data[o] = 30; d.data[o + 1] = 26; d.data[o + 2] = 20; d.data[o + 3] = Math.random() * 128; }
    x.putImageData(d, 0, 0);
  }
  if (!ctx._grain) ctx._grain = ctx.createPattern(grainCv, 'repeat');
  if (ctx._grainK !== FXU.value && ctx._grain.setTransform) { ctx._grainK = FXU.value; ctx._grain.setTransform(new DOMMatrix().scale(FXU.value)); }
  ctx.save(); ctx.globalCompositeOperation = 'source-atop'; ctx.globalAlpha = a; ctx.fillStyle = ctx._grain;
  ctx.fillRect(0, 0, w, h); ctx.restore();
}
function glitchPass(ctx, w, h, t, dpr) {
  if (Math.sin(t * 7.3) <= .985) return;
  var bh = Math.round(6 * dpr), y = Math.floor((t * 3.1 % 1) * h), g = glow(w, bh);
  g.drawImage(ctx.canvas, 0, y, w, bh, 0, 0, w, bh);
  ctx.clearRect(0, y, w, bh);
  ctx.drawImage(glowCv, 0, 0, w, bh, Math.round(4 * dpr), y, w, bh);
}
var INK = [31, 27, 46], PAPER = [240, 232, 212];
function ditherFn(d, sw, sh) {
  for (var y = 0; y < sh; y++) for (var x = 0; x < sw; x++) {
    var o = (y * sw + x) * 4;
    if (d[o + 3] < 128) { d[o + 3] = 0; continue; }
    var L = (.299 * d[o] + .587 * d[o + 1] + .114 * d[o + 2]) / 255;
    L = Math.min(1, Math.max(0, (L - .1) / .6));
    var c = L > (BAYER4[(y & 3) * 4 + (x & 3)] + .5) / 16 ? PAPER : INK;
    d[o] = c[0]; d[o + 1] = c[1]; d[o + 2] = c[2]; d[o + 3] = 255;
  }
}
function spriteFn(d, sw, sh) {
  var i, n = sw * sh;
  for (i = 0; i < n * 4; i += 4) {
    if (d[i + 3] < 128) { d[i + 3] = 0; continue; }
    d[i + 3] = 255;
    for (var c = 0; c < 3; c++) d[i + c] = Math.round(d[i + c] / 255 * 5) / 5 * 255;
  }
  var src = new Uint8ClampedArray(d);
  for (var y = 0; y < sh; y++) for (var x = 0; x < sw; x++) {
    var o = (y * sw + x) * 4;
    if (src[o + 3]) continue;
    var nb = [x > 0 ? o - 4 : -1, x < sw - 1 ? o + 4 : -1, y > 0 ? o - sw * 4 : -1, y < sh - 1 ? o + sw * 4 : -1];
    for (var k = 0; k < 4; k++) {
      var p = nb[k];
      if (p >= 0 && src[p + 3]) { d[o] = src[p] * .35; d[o + 1] = src[p + 1] * .35; d[o + 2] = src[p + 2] * .35; d[o + 3] = 255; break; }
    }
  }
}
function retroFn(d, sw, sh) {
  for (var y = 0; y < sh; y++) for (var x = 0; x < sw; x++) {
    var o = (y * sw + x) * 4;
    if (d[o + 3] < 128) { d[o + 3] = 0; continue; }
    d[o + 3] = 255;
    var th = (BAYER4[(y & 3) * 4 + (x & 3)] + .5) / 16;
    for (var c = 0; c < 3; c++) d[o + c] = Math.min(31, Math.max(0, Math.floor(d[o + c] / 255 * 31 + th))) * 255 / 31;
  }
}

/* Per-style switches. low: few segments; block: boxes for every primitive; line, lineCol, lineFx:
   the outline; unlit: the eye colour D is flat; shadow: false hides the ground shadow; deco: lines
   on each part; face: overrides for the fixed face keys; lights; post: a canvas pass. */
var STYLE_FX = {
  toon: { line: .035, lineCol: 0x1C2030, unlit: true },
  flat: { line: .02, lineCol: null, unlit: true },
  lowpoly: { low: true },
  ink: { line: .09, lineCol: 0x16161C, lineFx: 'brush', unlit: true,
    face: { D: function () { return new T.MeshBasicMaterial({ color: 0x16161C }); },
      P: function () { return new T.MeshBasicMaterial({ color: 0xC8102E, transparent: true, opacity: .45, depthWrite: false }); } },
    lights: { key: 2.2, hemi: 1.1, back: 0 },
    post: function (ctx, w, h) { grainPass(ctx, w, h, .14); } },
  hatch: { line: .03, lineCol: 0x1C2030, unlit: true, face: { P: hidden }, lights: { key: 2.8, hemi: 1.0, back: 0 } },
  halftone: { line: .035, lineCol: 0x111318, unlit: true,
    face: { D: function () { return new T.MeshBasicMaterial({ color: 0x111318 }); } },
    lights: { key: 2.8, hemi: 1.0, back: 1.0 } },
  dither: { shadow: false, lights: { key: 3.0, hemi: .9, back: .6 },
    post: function (ctx, w, h, t, dpr) { pixelPass(ctx, w, h, 2, dpr, ditherFn); } },
  pixel: { shadow: false, lights: { key: 3.0, hemi: 1.7, back: 0 },
    post: function (ctx, w, h, t, dpr) { pixelPass(ctx, w, h, 3, dpr, spriteFn); } },
  retro: { low: true, snap: true,
    face: { D: function () { return new T.MeshLambertMaterial({ color: 0x1C2030 }); } },
    lights: { key: 2.6, keyCol: 0xFFF1DC, hemi: 1.0, ground: 0x404858, back: .8 },
    post: function (ctx, w, h, t, dpr) { pixelPass(ctx, w, h, 2, dpr, retroFn); } },
  blocks: { block: true, lights: { key: 2.6, keyPos: [-4, 8, 5], back: .8, hemi: 1.6 } },
  holo: { unlit: true, shadow: false, disc: true,
    face: { D: function () { return additive(new T.MeshBasicMaterial({ color: 0xE8FDFF, opacity: .9 })); },
      H: function () { return additive(new T.MeshBasicMaterial({ color: 0xE8FDFF, opacity: .9 })); },
      P: hidden, K: hidden, G: function (b, def) { return additive(def()); }, I: function (b, def) { return additive(def()); },
      T: function (b, def) { return additive(def()); } },
    post: function (ctx, w, h, t, dpr) { glitchPass(ctx, w, h, t, dpr); } },
  neon: { low: true, sphSeg: [12, 8], unlit: true, shadow: false, deco: 'wire',
    face: { D: function (b) { return new T.MeshBasicMaterial({ color: mix(b.colors[1], 0xffffff, .3) }); }, H: hidden, P: hidden },
    post: function (ctx, w, h) { bloomPass(ctx, w, h); } },
  metal: { lights: { key: 2.6, back: 2.0, hemi: 1.2 } },
  wood: { face: { D: function () { return new T.MeshStandardMaterial({ color: 0x2A1B12, roughness: .5 }); } },
    lights: { key: 2.3, keyCol: 0xFFE9D2, back: 1.0, hemi: 1.5 } },
  paper: { low: true, deco: 'crease',
    face: { D: function () { return new T.MeshBasicMaterial({ color: 0x2B2B35 }); } },
    lights: { key: 1.6, hemi: 2.2, ground: 0xD8D2C8, back: .4 } },
  sticker: { line: .04, lineCol: 0xFFFFFF, unlit: true, shadow: false, lights: { key: 2.6, hemi: 1.6, back: 0 },
    post: function (ctx, w, h, t, dpr) { stickerPass(ctx, w, h, dpr); } },
  stone: { face: { D: function (b) { return new T.MeshStandardMaterial({ color: stoneCol(b.colors[0]).multiplyScalar(.35), roughness: 1 }); }, H: hidden, P: hidden },
    lights: { key: 3.0, keyPos: [-3, 8, 4], back: 1.8, backCol: 0xBFD4FF, hemi: .8 } }
};
/* neon tubes are saturated even for pale parts, so they glow in colour rather than white */
function neonCol(col) { var c = new T.Color(col), h = {}; c.getHSL(h); return c.setHSL(h.h, Math.max(h.s, .8), .62); }
function stoneCol(col) { var c = new T.Color(col), h = {}; c.getHSL(h); return c.setHSL(h.h, h.s * .15, .24 + h.l * .26); }
var decoCache = {};
function decoGeo(kind, geo, patch) {
  var key = kind + (patch ? 'p' : '') + geo.uuid;
  return decoCache[key] || (decoCache[key] = (kind === 'wire' && !patch) ? new T.WireframeGeometry(geo) : new T.EdgesGeometry(geo, patch ? 60 : 20));
}

function addRim(m, col, power, strength, alpha) {
  var key = 'rim' + col.getHexString() + power + strength + alpha;
  m.onBeforeCompile = function (sh) {
    sh.uniforms.rimCol = { value: col };
    sh.fragmentShader = sh.fragmentShader
      .replace('void main() {', 'uniform vec3 rimCol;\nvoid main() {')
      .replace('#include <dithering_fragment>', '#include <dithering_fragment>\n float rimF = pow(1.0 - clamp(dot(normalize(normal), normalize(vViewPosition)), 0.0, 1.0), ' + power.toFixed(2) + ');\n gl_FragColor.rgb += rimCol * rimF * ' + strength.toFixed(2) + ';\n gl_FragColor.a = min(1.0, gl_FragColor.a + rimF * ' + alpha.toFixed(2) + ');');
  };
  m.customProgramCacheKey = function () { return key; };
}
function outlineMat(col, th, fx) {
  var m = new T.MeshBasicMaterial({ color: col, side: T.BackSide });
  var w = th.toFixed(4) + (fx === 'brush' ? ' * (0.45 + 0.55 * sin(position.x * 7.1 + position.y * 4.3 + position.z * 5.7))' : '');
  m.onBeforeCompile = function (sh) {
    sh.vertexShader = sh.vertexShader.replace('#include <begin_vertex>', 'vec3 transformed = position + normalize(normal) * ' + w + ';');
  };
  m.customProgramCacheKey = function () { return 'ol' + th.toFixed(4) + (fx || ''); };
  return m;
}

function bodyMat(style, col) {
  var m;
  switch (style) {
    case 'clay':
      m = new T.MeshStandardMaterial({ color: col, roughness: .95, envMap: envTex, envMapIntensity: .45, bumpMap: getNoise(), bumpScale: 1.2 }); break;
    case 'vinyl':
      m = new T.MeshPhysicalMaterial({ color: col, roughness: .3, clearcoat: 1, clearcoatRoughness: .08, envMap: envTex, envMapIntensity: .9 }); break;
    case 'porcelain':
      m = new T.MeshPhysicalMaterial({ color: mix(col, 0xffffff, .5), roughness: .14, clearcoat: 1, clearcoatRoughness: .04, envMap: envTex, envMapIntensity: .45 }); break;
    case 'jelly':
      m = new T.MeshPhysicalMaterial({ color: col, roughness: .06, clearcoat: 1, envMap: envTex, envMapIntensity: .7, transparent: true, opacity: .72, emissive: col, emissiveIntensity: .5 });
      addRim(m, mix(col, 0xffffff, .75), 2.2, .75, .45); break;
    case 'plush':
      m = new T.MeshPhysicalMaterial({ color: col, roughness: 1, sheen: 1, sheenRoughness: .45, sheenColor: mix(col, 0xffffff, .6), envMap: envTex, envMapIntensity: .3, bumpMap: getNoise(), bumpScale: 3 });
      addRim(m, mix(col, 0xffffff, .5), 1.4, .32, 0); break;
    case 'toon':
      m = new T.MeshToonMaterial({ color: col, gradientMap: getToon() }); break;
    case 'flat':
      m = new T.MeshBasicMaterial({ color: col }); break;
    case 'lowpoly':
      m = new T.MeshStandardMaterial({ color: col, roughness: .75, flatShading: true, envMap: envTex, envMapIntensity: .5 }); break;
    case 'ink':
      m = new T.MeshToonMaterial({ color: mix(col, 0xF3EDE0, .6), gradientMap: getInkTex() }); break;
    case 'hatch':
      m = SHADE(new T.MeshLambertMaterial({ color: col }), 'hatch', HATCH_GLSL, .9); break;
    case 'halftone':
      var hs = {}, bc = new T.Color(col); bc.getHSL(hs); bc.setHSL(hs.h, Math.min(1, hs.s * 1.2), hs.l);
      m = SHADE(new T.MeshLambertMaterial({ color: bc }), 'dots', DOTS_GLSL, 1.0); break;
    case 'dither': case 'retro':
      m = new T.MeshLambertMaterial({ color: col }); break;
    case 'pixel':
      m = new T.MeshToonMaterial({ color: col, gradientMap: getToon() }); break;
    case 'blocks':
      m = new T.MeshLambertMaterial({ color: col, flatShading: true }); break;
    case 'holo':
      m = holoMat(col); break;
    case 'neon':
      m = new T.MeshBasicMaterial({ color: 0x080A12, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 }); break;
    case 'metal':
      m = new T.MeshPhysicalMaterial({ color: mix(col, 0xffffff, .25), metalness: 1, roughness: .14, clearcoat: .6, clearcoatRoughness: .1, envMap: getMetalEnv(), envMapIntensity: 1.3 }); break;
    case 'wood':
      m = new T.MeshPhysicalMaterial({ color: mix(col, 0xB07A45, .65), map: getWood(), bumpMap: getWood(), bumpScale: .5, roughness: .6, clearcoat: .4, clearcoatRoughness: .35, envMap: envTex, envMapIntensity: .4 });
      shapeUv(m, 1, .5); break;
    case 'paper':
      m = new T.MeshLambertMaterial({ color: mix(col, 0xffffff, .1), flatShading: true, map: getPaper() }); break;
    case 'sticker':
      m = new T.MeshToonMaterial({ color: col, gradientMap: getToon2() }); break;
    case 'stone':
      m = new T.MeshStandardMaterial({ color: stoneCol(col), roughness: 1, bumpMap: getStone(), bumpScale: 5, envMap: envTex, envMapIntensity: .25 });
      shapeUv(m, 3, 1.5); break;
    default:
      m = new T.MeshStandardMaterial({ color: col, roughness: .55, envMap: envTex, envMapIntensity: .55 });
      addRim(m, mix(col, 0xffffff, .55), 2.6, .5, 0);
  }
  return m;
}

/* ---------- geometry ---------- */
function superSphere(e, ws, hs) {
  var g = new T.SphereGeometry(1, ws, hs), p = g.attributes.position, n = g.attributes.normal;
  var f = function (v) { return (v < 0 ? -1 : 1) * Math.pow(Math.abs(v), e); };
  var k = 2 / e - 1, v = new T.Vector3();
  for (var i = 0; i < p.count; i++) {
    var x = f(p.getX(i)), y = f(p.getY(i)), z = f(p.getZ(i));
    p.setXYZ(i, x, y, z);
    v.set((x < 0 ? -1 : 1) * Math.pow(Math.abs(x), k), (y < 0 ? -1 : 1) * Math.pow(Math.abs(y), k), (z < 0 ? -1 : 1) * Math.pow(Math.abs(z), k)).normalize();
    n.setXYZ(i, v.x, v.y, v.z);
  }
  return g;
}
function lathe(fn, steps, seg) {
  var pts = [];
  for (var i = 0; i <= steps; i++) { var q = fn(i / steps); pts.push(new T.Vector2(Math.max(q[0], 0.0001), q[1])); }
  return new T.LatheGeometry(pts, seg);
}

/* ---------- builder ---------- */
function Builder(style, colors) {
  this.style = style; this.colors = colors; this.mats = {};
  var fx = this.fx = STYLE_FX[style] || {};
  this.low = !!fx.low; this.block = !!fx.block;
  this.line = fx.line || 0;
  this.unlit = !!fx.unlit;
}
/* '2:k' (double-sided) and 'B:k' (back side) wrap any key k; unwrap gives [k, side or null] */
function unwrapKey(k) {
  var s = String(k);
  if (s.length > 2 && s.charAt(1) === ':' && (s.charAt(0) === '2' || s.charAt(0) === 'B')) {
    var r = s.slice(2);
    return [/^\d+$/.test(r) ? parseInt(r, 10) : r, s.charAt(0) === '2' ? T.DoubleSide : T.BackSide];
  }
  return [k, null];
}
Builder.prototype.hex = function (k) {
  k = unwrapKey(k)[0];
  if (typeof k === 'number') return k;
  if (k === 'K') return 0x0E1018;
  if (k === 'a') return this.colors[0];
  if (k === 'b') return this.colors[1];
  return FIXED[k];
};
Builder.prototype.mat = function (k) {
  var key = String(k);
  if (this.mats[key]) return this.mats[key];
  var m, st = this.style, uw = unwrapKey(k), self = this;
  k = uw[0];
  var ov = this.fx.face && this.fx.face[String(k).charAt(0)];
  if (ov && 'DHGITPKL'.indexOf(String(k).charAt(0)) >= 0) {
    m = ov(this, function () { var f = self.fx; self.fx = {}; var d = self.mat(k); delete self.mats[String(k)]; self.fx = f; return d; });
  } else if (k === 'K') {
    m = new T.MeshBasicMaterial({ color: 0x0E1018 });
  } else if (k === 'L' || /^L:\d+$/.test(k)) {
    m = new T.MeshBasicMaterial({ color: mix(k === 'L' ? this.colors[1] : parseInt(k.slice(2), 10), 0xffffff, .2), transparent: true, opacity: .3, depthWrite: false, blending: T.AdditiveBlending });
  } else if (/^I:\d+$/.test(k)) {
    m = new T.MeshBasicMaterial({ color: parseInt(k.slice(2), 10) });
  } else if (k === 'D') {
    m = this.unlit ? new T.MeshBasicMaterial({ color: 0x1C2030 }) : new T.MeshStandardMaterial({ color: 0x1C2030, roughness: .12, envMap: envTex, envMapIntensity: 1.1, flatShading: this.low });
  } else if (k === 'H') {
    m = new T.MeshBasicMaterial({ color: 0xffffff });
  } else if (k === 'G') {
    m = new T.MeshBasicMaterial({ color: mix(this.colors[0], 0xffffff, .55) });
  } else if (k === 'I') {
    m = new T.MeshBasicMaterial({ color: mix(this.colors[1], 0xffffff, .25) });
  } else if (k === 'T') {
    m = new T.MeshBasicMaterial({ color: 0xFF7D92 });
  } else if (String(k).charAt(0) === 'P' && String(k).length > 1) {
    m = new T.MeshBasicMaterial({ color: parseInt(String(k).slice(2), 10), transparent: true, opacity: st === 'flat' || st === 'toon' ? .6 : .5, depthWrite: false });
  } else if (k === 'P') {
    m = new T.MeshBasicMaterial({ color: 0xFF7D92, transparent: true, opacity: st === 'flat' || st === 'toon' ? .6 : .42, depthWrite: false });
  } else {
    m = bodyMat(st, new T.Color(this.hex(k)));
  }
  if (uw[1]) m.side = uw[1];
  if (this.fx.snap) snapVerts(m);
  this.mats[key] = m;
  return m;
};
Builder.prototype.add = function (parent, geo, k, pos, scl, rot) {
  var m = new T.Mesh(geo, this.mat(k));
  if (pos) m.position.set(pos[0], pos[1], pos[2]);
  if (scl) { if (typeof scl === 'number') m.scale.setScalar(scl); else m.scale.set(scl[0], scl[1], scl[2]); }
  if (rot) m.rotation.set(rot[0], rot[1], rot[2]);
  if (this.line && !this.noLine && 'DHGITPKLB'.indexOf(String(k).charAt(0)) < 0) {
    var s = m.scale, mx = Math.max(s.x, s.y, s.z);
    var oc = this.fx.lineCol != null ? new T.Color(this.fx.lineCol) : mix(this.hex(k), 0x000000, .45);
    var o = new T.Mesh(geo, outlineMat(oc, this.line / mx, this.fx.lineFx));
    m.add(o);
  }
  if (this.fx.deco && 'DHGITPKLB'.indexOf(String(k).charAt(0)) < 0) {
    var lk = 'deco:' + k, lm = this.mats[lk];
    if (!lm) lm = this.mats[lk] = this.fx.deco === 'wire' ? new T.LineBasicMaterial({ color: neonCol(this.hex(k)) })
      : new T.LineBasicMaterial({ color: mix(this.hex(k), 0xffffff, .6), transparent: true, opacity: .65 });
    m.add(new T.LineSegments(decoGeo(this.fx.deco, geo, this._patch), lm));
  }
  parent.add(m);
  return m;
};
Builder.prototype.sph = function () {
  var q = this.fx.sphSeg;
  return this._s || (this._s = this.block ? superSphere(.22, 24, 16) : this.low ? new T.SphereGeometry(1, q ? q[0] : 9, q ? q[1] : 6) : new T.SphereGeometry(1, 48, 32));
};
Builder.prototype.sup = function (e) { return this.block ? superSphere(Math.min(e, .3), 24, 16) : this.low ? superSphere(e, 8, 6) : superSphere(e, 56, 40); };
Builder.prototype.cap = function (r, len) { return this.block ? new T.BoxGeometry(2 * r, len + 2 * r, 2 * r) : this.low ? new T.CapsuleGeometry(r, len, 2, 7) : new T.CapsuleGeometry(r, len, 10, 24); };
Builder.prototype.cone = function (r, h) {
  if (this.block) return new T.CylinderGeometry(r * .25, r, h, 4, 1).rotateY(PI / 4).translate(0, h / 2, 0);
  /* a cone with a rounded tip and base */
  return lathe(function (t) {
    var y = t * h, rr = r * Math.pow(1 - t, .8) * Math.min(1, Math.pow(t * 9 + .02, .5));
    return [rr + (t < 1 ? r * .06 * (1 - t) : 0), y];
  }, this.low ? 4 : 18, this.low ? 6 : 28);
};
Builder.prototype.cyl = function (r, h) { return this.block ? new T.BoxGeometry(1.8 * r, h, 1.8 * r) : new T.CylinderGeometry(r, r, h, this.low ? 7 : 28); };
Builder.prototype.arc = function (parent, k, r, tube, arc, up) {
  /* a curved line with round ends; up = true for an arch, false for a smile */
  var g = new T.Group();
  var geo = new T.TorusGeometry(r, tube, this.low || this.block ? 4 : 10, this.low || this.block ? 6 : 28, arc);
  this.add(g, geo, k);
  this.add(g, this.sph(), k, [r, 0, 0], tube);
  this.add(g, this.sph(), k, [r * Math.cos(arc), r * Math.sin(arc), 0], tube);
  g.rotation.z = up ? PI / 2 - arc / 2 : -(PI / 2 + arc / 2);
  parent.add(g);
  return g;
};

/* ---------- part helpers (b = the Builder passed to pre and extra) ----------
  Geometry (returns a geometry, use with b.add):
    b.partSphere(thetaLen)       sphere cap from the top pole down thetaLen radians (hoods, hair, caps)
    b.hemiUp() / b.hemiLo()      upper / lower half sphere
    b.torus(R, tube, arc = 2π)   ring in the xy plane (rotate [π/2,0,0] to lie flat)
    b.poly(kind)                 'oct' | 'ico' | 'tet' | 'dod', radius 1, faceted in every style
  Parts (build and add, return the mesh or group):
    b.strand(parent, k, pts, r0, r1 = r0)        capsules joining points [[x,y,z],...]; radius r0 -> r1
    b.spike(parent, k, r, h, pos, dir = pos)     cone with its base at pos and tip along dir
    b.sheet(parent, kOut, kIn, rTop, rBot, h, arcDeg, pos, rot, scl)
                                                 open cylinder wall centred on the back (-z): capes,
                                                 collars, coat skirts; kIn colours the inside
    b.band(f, t, thick, k)                       ring hugging the body at height t * body.h, half-height thick
    b.place(group, targets, part, yaw, pitch, lift, centre)
                                                 as before; centre [x,y,z] in group space starts the rays
    b.eye(type, s, side) / b.mouth(type, s) / b.brow(type, s, side)   face parts (types below)
  Outside the Builder (Chibi.util, besides the older lathe, superSphere, ears, tail, taperTube, mix,
    revolve, decal, scarf): front(f, t) = front surface z of the body at height t * body.h (super
    bodies: wb * d); belly(b, f, k, y, ru, rv); plate(b, parent, k, p, n, h, w); PI.
    A design entry is { id, name, mood, note, colors: [a, b], cfg, pre(b, f), extra(b, f) };
    see chibi-designs-2.js. Parts that eyes or mouth sit on go in pre (f.faceOn / f.mouthOn).
  Keys: 'K' matte black (holes, slits), 'L' additive glow halo (colour b), '2:k' double-sided k,
    'B:k' back side of k (no outline). Face keys 'DHGITPKL' and 'B:' keys never get outlines.
  Face cfg: eyeCol, mouthCol (replace 'D'), scleraCol (default 'H'), lidCol (default head.col),
    brow, browY (deg above eyeY, default 13), browS (default eyeS), browCol (default 'D'),
    glowCol (hex number; colours 'I' and 'L' of the glow, slit, holeGlow and lens eyes; default colour b).
    Keys 'I:<decimal>' and 'L:<decimal>' give a glow or halo of any colour, e.g. 'I:' + 0xFFD27A.
  Figure cfg: arm.hide, leg.hide, body.hide (no meshes; sizes still apply), float (lift in units),
    head.shape 'poly' with head.poly kind.
  Eyes: oval dot tall sparkle ring happy closed screen screenHappy none, and
    half angry sad sharp pupil pupilLid slit glow hole holeGlow line cross lens.
  Brows: flat angry sad arch thick.  Mouths: smile tiny wide screen cat o open, and
    flat frown smirk fangs grin stitch vent.
*/
Builder.prototype.partSphere = function (len) { return new T.SphereGeometry(1, this.low ? 9 : 48, this.low ? 5 : 24, 0, PI * 2, 0, len); };
Builder.prototype.hemiUp = function () { return this.partSphere(PI / 2); };
Builder.prototype.hemiLo = function () { return new T.SphereGeometry(1, this.low ? 9 : 48, this.low ? 5 : 24, 0, PI * 2, PI / 2, PI / 2); };
Builder.prototype.torus = function (R, tube, arc) { return new T.TorusGeometry(R, tube, this.low ? 4 : 10, this.low ? 8 : 40, arc == null ? PI * 2 : arc); };
Builder.prototype.poly = function (kind) {
  var G = { oct: T.OctahedronGeometry, ico: T.IcosahedronGeometry, tet: T.TetrahedronGeometry, dod: T.DodecahedronGeometry }[kind] || T.OctahedronGeometry;
  return new G(1, 0);
};
var UP = new T.Vector3(0, 1, 0);
Builder.prototype.strand = function (parent, k, pts, r0, r1) {
  var g = new T.Group(), n = pts.length;
  if (r1 == null) r1 = r0;
  for (var i = 0; i < n - 1; i++) {
    var a = new T.Vector3().fromArray(pts[i]), c = new T.Vector3().fromArray(pts[i + 1]);
    var r = r0 + (r1 - r0) * i / Math.max(1, n - 2), len = a.distanceTo(c);
    var m = this.add(g, this.cap(r, len), k, [(a.x + c.x) / 2, (a.y + c.y) / 2, (a.z + c.z) / 2]);
    m.quaternion.setFromUnitVectors(UP, c.sub(a).normalize());
  }
  parent.add(g);
  return g;
};
Builder.prototype.spike = function (parent, k, r, h, pos, dir) {
  var m = this.add(parent, this.cone(r, h), k, pos);
  m.quaternion.setFromUnitVectors(UP, new T.Vector3().fromArray(dir || pos).normalize());
  return m;
};
Builder.prototype.sheet = function (parent, kOut, kIn, rTop, rBot, h, arcDeg, pos, rot, scl) {
  var a = arcDeg * PI / 180, geo = new T.CylinderGeometry(rTop, rBot, h, this.low ? 8 : 40, 1, true, PI - a / 2, a);
  var g = new T.Group();
  if (pos) g.position.fromArray(pos);
  if (rot) g.rotation.set(rot[0], rot[1], rot[2]);
  if (scl) { if (typeof scl === 'number') g.scale.setScalar(scl); else g.scale.fromArray(scl); }
  this.add(g, geo, kOut); this.add(g, geo, 'B:' + kIn);
  parent.add(g);
  return g;
};
Builder.prototype.band = function (f, t, thick, k) {
  var Bd = f.cfg.body, h = f.bodyH;
  if (Bd.shape === 'super') return this.add(f.body, this.sph(), k, [0, t * h, 0], [Bd.wb * 1.03, thick, Bd.wb * Bd.d * 1.03]);
  var t0 = t - thick / h, t1 = t + thick / h, rB = f.bodyR, lift = .012 + thick * .25;
  return this.add(f.body, revolve(this, function (u) { var v = t0 + (t1 - t0) * u; return [rB(v) + lift * Math.pow(Math.sin(PI * u), .35), v * h]; }, 10, 48), k, null, [1, 1, f.bodyD]);
};
/* front surface z of the body at height t * body.h (the spec's F(t)) */
function front(f, t) { var Bd = f.cfg.body; return Bd.shape === 'super' ? Bd.wb * Bd.d : f.bodyR(t) * f.bodyD; }

/* ---------- face parts; local +z points out of the head ---------- */
Builder.prototype.eye = function (type, s, side) {
  var was = this.noLine; this.noLine = true;
  var g = this.eye0(type, s, side == null ? 1 : side);
  this.noLine = was;
  return g;
};
Builder.prototype.eye0 = function (type, s, side) {
  var b = this, g = new T.Group(), lid = new T.Group(); g.add(lid); g.userData.lid = lid;
  var w = .13 * s, h = .19 * s, d = .05 * s, D = b.eyeK || 'D', I = b.glowK || 'I', L = b.haloK || 'L';
  var q = new T.Group(); lid.add(q);
  var flatCap = function (k, r, len, pos, rz) { return b.add(q, b.cap(r, len), k, pos, null, [0, 0, rz == null ? PI / 2 : rz]); };
  if (type === 'none') return g;
  if (type === 'happy') { b.arc(lid, D, .12 * s, .03 * s, PI * .8, true).position.y = -.05 * s; return g; }
  if (type === 'closed') { b.arc(lid, D, .12 * s, .03 * s, PI * .8, false).position.y = .05 * s; return g; }
  if (type === 'screen') { b.add(lid, b.sph(), 'G', null, [.1 * s, .17 * s, .03]); return g; }
  if (type === 'screenHappy') { b.arc(lid, 'G', .12 * s, .035 * s, PI * .8, true).position.y = -.05 * s; return g; }
  if (type === 'half' || type === 'angry' || type === 'sad') {
    b.add(q, b.hemiLo(), D, [0, .04 * s, 0], [.13 * s, .16 * s, d]);
    flatCap(D, .024 * s, .24 * s, [0, .04 * s, 0]);
    b.add(q, b.sph(), 'H', [-.05 * s, -.02 * s, .04 * s], [.035 * s, .035 * s, .02 * s]);
    q.rotation.z = type === 'angry' ? .38 * side : type === 'sad' ? -.3 * side : 0;
    return g;
  }
  if (type === 'sharp') {
    b.add(q, b.sph(), D, null, [.16 * s, .075 * s, d]);
    b.add(q, b.sph(), 'H', [-.04 * s, .015 * s, .04 * s], [.03 * s, .03 * s, .02 * s]);
    q.rotation.z = .25 * side;
    return g;
  }
  if (type === 'pupil' || type === 'pupilLid') {
    b.add(q, b.sph(), b.scleraK || 'H', null, [.14 * s, .15 * s, .04 * s]);
    b.add(q, b.sph(), D, [0, 0, .02 * s], [.06 * s, .075 * s, d]);
    b.add(q, b.sph(), 'H', [-.02 * s, .03 * s, .07 * s], [.02 * s, .02 * s, .01 * s]);
    if (type === 'pupilLid') {
      b.add(q, b.hemiUp(), b.skin || 'a', [0, .005 * s, 0], [.155 * s, .11 * s, .085 * s]);
      flatCap(D, .018 * s, .28 * s, [0, .005 * s, .06 * s]);
      q.rotation.z = -.12 * side;
    }
    return g;
  }
  if (type === 'slit') { flatCap(I, .035 * s, .2 * s, null); b.add(q, b.sph(), L, [0, 0, -.005], [.2 * s, .09 * s, .02 * s]); return g; }
  if (type === 'glow') { b.add(q, b.sph(), I, null, [.065 * s, .065 * s, .035 * s]); b.add(q, b.sph(), L, null, [.14 * s, .14 * s, .02 * s]); return g; }
  if (type === 'hole' || type === 'holeGlow') {
    b.add(q, b.sph(), 'K', [0, 0, -.005], [.13 * s, .16 * s, .02 * s]);
    if (type === 'holeGlow') b.add(q, b.sph(), I, [0, 0, .012], [.035 * s, .035 * s, .035 * s]);
    return g;
  }
  if (type === 'line') { flatCap(D, .022 * s, .2 * s, null); return g; }
  if (type === 'cross') { flatCap(D, .022 * s, .17 * s, null, PI / 4); flatCap(D, .022 * s, .17 * s, null, -PI / 4); return g; }
  if (type === 'lens') { b.add(q, b.torus(.15 * s, .035 * s), 'b'); b.add(q, b.sph(), I, [0, 0, .01], [.13 * s, .13 * s, .02 * s]); return g; }
  if (type === 'dot') { w = h = .115 * s; }
  if (type === 'tall') { w = .09 * s; h = .23 * s; }
  if (type === 'sparkle') { w = .2 * s; h = .26 * s; }
  if (type === 'ring') { b.add(lid, b.sph(), 'H', [0, 0, -.01], [.2 * s, .2 * s, d * .6]); w = h = .12 * s; }
  b.add(lid, b.sph(), D, null, [w, h, d]);
  if (type === 'sparkle') {
    b.add(lid, b.sph(), 'I', [0, -h * .38, d * .55], [w * .68, h * .46, d * .6]);
    b.add(lid, b.sph(), 'H', [-w * .3, h * .36, d * .9], [w * .34, w * .34, d * .5]);
    b.add(lid, b.sph(), 'H', [w * .34, -h * .1, d * .9], [w * .16, w * .16, d * .5]);
  } else if (type !== 'tall' || s > 0) {
    b.add(lid, b.sph(), 'H', [-w * .28, h * .36, d * .85], [w * .32, w * .32, d * .5]);
  }
  return g;
};
/* A brow for one side; s = browS. Not part of the blink. */
Builder.prototype.brow = function (type, s, side) {
  var b = this, g = new T.Group(), k = b.browK || 'D', was = b.noLine;
  side = side == null ? 1 : side; b.noLine = true;
  var bar = function (r, len, rz) { b.add(g, b.cap(r * s, len * s), k, null, null, [0, 0, rz]); };
  if (type === 'flat') bar(.026, .15, PI / 2);
  if (type === 'angry') bar(.026, .15, PI / 2 + .45 * side);
  if (type === 'sad') bar(.026, .15, PI / 2 - .35 * side);
  if (type === 'arch') b.arc(g, k, .1 * s, .026 * s, PI * .6, true);
  if (type === 'thick') bar(.045, .17, PI / 2 + .15 * side);
  b.noLine = was;
  return g;
};
Builder.prototype.mouth = function (type, s) {
  var was = this.noLine; this.noLine = true;
  var g = this.mouth0(type, s);
  this.noLine = was;
  return g;
};
Builder.prototype.mouth0 = function (type, s) {
  var b = this, g = new T.Group(), D = b.mouthK || 'D', i;
  var bar = function (k, r, len, x, y, z) { b.add(g, b.cap(r, len), k, [x || 0, y || 0, z || 0], null, [0, 0, PI / 2]); };
  if (type === 'smile' || type === 'fangs') b.arc(g, D, .1 * s, .024 * s, PI * .72, false).position.y = .06 * s;
  if (type === 'fangs') [-1, 1].forEach(function (k) { b.add(g, b.cone(.03 * s, .07 * s), 'H', [k * .05 * s, -.025 * s, .01], null, [0, 0, PI]); });
  if (type === 'tiny') b.arc(g, D, .055 * s, .02 * s, PI * .8, false).position.y = .035 * s;
  if (type === 'wide') { var a = b.arc(g, D, .3 * s, .026 * s, PI * .5, false); a.position.y = .24 * s; }
  if (type === 'screen') b.arc(g, 'G', .09 * s, .026 * s, PI * .72, false).position.y = .05 * s;
  if (type === 'cat') {
    b.arc(g, D, .055 * s, .02 * s, PI * .85, false).position.set(-.055 * s, .035 * s, 0);
    b.arc(g, D, .055 * s, .02 * s, PI * .85, false).position.set(.055 * s, .035 * s, 0);
  }
  if (type === 'o') b.add(g, b.sph(), D, null, [.05 * s, .06 * s, .03]);
  if (type === 'open') {
    var half = b.low ? new T.SphereGeometry(1, 8, 4, 0, PI * 2, PI / 2, PI / 2) : new T.SphereGeometry(1, 32, 16, 0, PI * 2, PI / 2, PI / 2);
    b.add(g, half, D, [0, .04 * s, 0], [.13 * s, .15 * s, .04]);
    b.add(g, b.sph(), D, [0, .04 * s, 0], [.13 * s, .018 * s, .04]);
    b.add(g, b.sph(), 'T', [0, -.055 * s, .028], [.075 * s, .045 * s, .02]);
  }
  if (type === 'flat') bar(D, .018 * s, .12 * s);
  if (type === 'frown') b.arc(g, D, .09 * s, .022 * s, PI * .6, true).position.y = -.05 * s;
  if (type === 'smirk') { var sm = b.arc(g, D, .08 * s, .02 * s, PI * .5, false); sm.position.set(.03 * s, .05 * s, 0); sm.rotation.z += .25; }
  if (type === 'grin') {
    b.add(g, b.sup(.5), D, [0, 0, -.01], [.19 * s, .075 * s, .025]);
    b.add(g, b.sup(.5), 'H', null, [.17 * s, .055 * s, .03]);
    [-.06, 0, .06].forEach(function (x) { b.add(g, b.cap(.006 * s, .07 * s), D, [x * s, 0, .025]); });
  }
  if (type === 'stitch') { bar(D, .012 * s, .26 * s); for (i = -2; i <= 2; i++) b.add(g, b.cap(.012 * s, .07 * s), D, [i * .06 * s, 0, 0]); }
  if (type === 'vent') [.03, 0, -.03].forEach(function (y) { bar('K', .014 * s, .16 * s, 0, y * s); });
  return g;
};

/* Put a part on the surface of a mesh, seen from the head's centre along a direction. */
var ray = new T.Raycaster(), Z = new T.Vector3(0, 0, 1);
Builder.prototype.place = function (head, targets, part, yawDeg, pitchDeg, lift, centre) {
  var y = yawDeg * PI / 180, p = pitchDeg * PI / 180;
  var dir = new T.Vector3(Math.sin(y) * Math.cos(p), Math.sin(p), Math.cos(y) * Math.cos(p));
  var c = centre ? head.localToWorld(new T.Vector3(centre[0], centre[1], centre[2])) : head.getWorldPosition(new T.Vector3());
  ray.set(c.clone().addScaledVector(dir, 9), dir.clone().negate());
  var hit = ray.intersectObjects(targets, false)[0];
  var pt = hit ? hit.point : c.clone().addScaledVector(dir, 1);
  head.worldToLocal(pt);
  part.position.copy(pt).addScaledVector(dir, lift || 0);
  part.quaternion.setFromUnitVectors(Z, dir);
  head.add(part);
  return part;
};

/* ---------- the figure ---------- */
var BASE = {
  head: { shape: 'sphere', r: [1, .95, .95], col: 'a' },
  body: { shape: 'lathe', h: 1.0, wb: .66, wt: .46, d: .86, col: 'a' },
  arm: { len: .46, r: .125, col: 'a', hand: 'a' },
  leg: { len: .28, r: .15, gap: .25, col: 'a', foot: 'b' },
  face: { eye: 'oval', eyeX: 22, eyeY: -5, eyeS: 1, mouth: 'smile', mouthY: -22, mouthS: 1, blush: true }
};
function merge(a, b) {
  var o = {}, k;
  for (k in a) o[k] = a[k];
  for (k in b || {}) o[k] = (b[k] && typeof b[k] === 'object' && !Array.isArray(b[k]) && typeof a[k] === 'object') ? merge(a[k], b[k]) : b[k];
  return o;
}

function buildFigure(design, style, colors, over, variant, accessory) {
  var cfg = merge(merge(merge(BASE, design.cfg), (variant && variant.cfg) || {}), over || {});
  var b = new Builder(style, colors);
  var root = new T.Group(), fig = { root: root, eyes: [], b: b, cfg: cfg, opt: (variant && variant.opt) || {}, accessory: accessory || 'none' };
  var L = cfg.leg, Bd = cfg.body, Hd = cfg.head, A = cfg.arm, F = cfg.face;
  var footH = L.r * .8, y0 = footH + L.len * .8;
  b.eyeK = F.eyeCol || 'D'; b.mouthK = F.mouthCol || 'D'; b.scleraK = F.scleraCol || 'H'; b.browK = F.browCol || 'D';
  b.skin = F.lidCol || Hd.col;
  if (F.glowCol != null) { b.glowK = 'I:' + F.glowCol; b.haloK = 'L:' + F.glowCol; }
  if (cfg.float) root.position.y = cfg.float;

  /* legs and feet */
  if (!L.hide) [-1, 1].forEach(function (s) {
    b.add(root, b.cap(L.r, L.len), L.col, [s * L.gap, footH + L.len / 2, 0]);
    b.add(root, b.sph(), L.foot, [s * L.gap, footH * .9, L.r * .55], [L.r * 1.3, footH * .95, L.r * 1.85]);
  });

  /* body */
  var body = new T.Group(); body.position.y = y0; root.add(body); fig.body = body;
  var rB = function (t) { return (Bd.wb + (Bd.wt - Bd.wb) * t * t * (3 - 2 * t)) * Math.pow(Math.sin(PI * (.04 + .92 * t)), .5); };
  fig.bodyR = rB; fig.bodyH = Bd.h; fig.bodyD = Bd.d;
  if (Bd.shape === 'super') fig.bodyMesh = b.add(body, b.sup(Bd.e || .6), Bd.col, [0, Bd.h / 2, 0], [Bd.wb, Bd.h / 2, Bd.wb * Bd.d]);
  else if (b.block) fig.bodyMesh = b.add(body, b.sup(.25), Bd.col, [0, Bd.h / 2, 0], [(Bd.wb + Bd.wt) / 2, Bd.h / 2, (Bd.wb + Bd.wt) / 2 * Bd.d]);
  else fig.bodyMesh = b.add(body, lathe(function (t) { return [rB(t), t * Bd.h]; }, b.low ? 5 : 28, b.low ? 8 : 40), Bd.col, null, [1, 1, Bd.d]);
  if (Bd.hide) body.remove(fig.bodyMesh);

  /* arms */
  var pose = cfg.pose || {};
  fig.arms = [-1, 1].map(function (s) {
    var g = new T.Group(), ty = .7;
    g.position.set(s * (Bd.shape === 'super' ? Bd.wb * .95 : b.block ? (Bd.wb + Bd.wt) / 2 * .98 : rB(ty) * .86), Bd.h * ty, 0);
    var ang = s < 0 ? (pose.armR == null ? .55 : pose.armR) : (pose.armL == null ? 2.0 : pose.armL);
    g.rotation.z = s * ang; g.userData.base = s * ang;
    var az = A.flat ? .5 : 1, ax = A.flat ? 1.5 : 1;
    if (A.hide) { /* empty group, so the arm wave still has something to turn */ }
    else if (A.wing) b.add(g, b.sph(), A.col, [0, -A.len * .5, 0], [A.r * 1.25, A.len * .68, A.r * .9], [0, 0, 0]);
    else {
      b.add(g, b.cap(A.r, A.len), A.col, [0, -A.len / 2, 0], [ax, 1, az]);
      b.add(g, b.sph(), A.hand, [0, -A.len - A.r * .35, 0], [A.r * 1.4 * ax, A.r * 1.4, A.r * 1.4 * az]);
    }
    body.add(g);
    return g;
  });

  /* head */
  var head = new T.Group(); root.add(head); fig.head = head;
  head.position.y = y0 + Bd.h * (cfg.neck == null ? .9 : cfg.neck) + Hd.r[1] * .8;
  if (Hd.shape === 'super') fig.headMesh = b.add(head, b.sup(Hd.e || .6), Hd.col, null, Hd.r);
  else if (b.block && Hd.shape === 'drop') {
    /* a block with a pointed roof, so the drop keeps its tip */
    fig.headMesh = b.add(head, b.sph(), Hd.col, null, Hd.r);
    b.add(head, b.cone(1.08, 1.0), Hd.col, [0, .7 * Hd.r[1], 0], Hd.r);
  } else if (Hd.shape === 'drop') fig.headMesh = b.add(head, lathe(function (t) {
    var a = PI * (1 - t), cz = Math.cos(a);
    return [Math.sin(a) * Math.pow(Math.sin(a / 2), .75) * 1.08, cz + .62 * Math.pow(Math.max(0, cz), 2.2)];
  }, b.low ? 7 : 48, b.low ? 9 : 48), Hd.col, null, Hd.r);
  else if (Hd.shape === 'poly') fig.headMesh = b.add(head, b.poly(Hd.poly), Hd.col, null, Hd.r);
  else fig.headMesh = b.add(head, b.sph(), Hd.col, null, Hd.r);
  fig.faceOn = [fig.headMesh];
  fig.mouthOn = null;

  root.updateMatrixWorld(true);
  if (design.pre) { design.pre(b, fig); root.updateMatrixWorld(true); }

  /* face */
  if (F.eye !== 'none') [-1, 1].forEach(function (s) {
    var type = (s > 0 && F.eyeL) ? F.eyeL : F.eye;
    var e = b.place(head, fig.faceOn, b.eye(type, F.eyeS, s), s * F.eyeX, F.eyeY, F.eyeLift == null ? .012 : F.eyeLift);
    fig.eyes.push(e.userData.lid);
  });
  if (F.brow && F.brow !== 'none') [-1, 1].forEach(function (s) {
    b.place(head, fig.faceOn, b.brow(F.brow, F.browS == null ? F.eyeS : F.browS, s), s * (F.eyeX + 1), F.eyeY + (F.browY == null ? 13 : F.browY), .015);
  });
  if (F.mouth !== 'none') b.place(head, fig.mouthOn || fig.faceOn, b.mouth(F.mouth, F.mouthS), 0, F.mouthY, .014);
  if (F.blush) [-1, 1].forEach(function (s) {
    var g = new T.Group();
    b.add(g, b.sph(), F.blushCol ? 'P:' + F.blushCol : 'P', null, [.14 * F.eyeS, .085 * F.eyeS, .012]);
    b.place(head, fig.faceOn, g, s * (F.eyeX + 14), F.eyeY - 15, .01);
  });
  if (design.extra) design.extra(b, fig);
  if (pose.tilt) head.rotation.z = pose.tilt;

  /* shadow on the ground */
  var sh = new T.Mesh(new T.PlaneGeometry(1, 1), new T.MeshBasicMaterial({ map: getShadow(), transparent: true, depthWrite: false }));
  sh.rotation.x = -PI / 2; sh.position.y = .005; sh.scale.set(2.3, 1.5, 1); sh.renderOrder = -1;
  if (b.fx.shadow === false) sh.visible = false;
  fig.shadow = sh;
  return fig;
}

/* ---------- designs ---------- */
function ears(b, fig, fn) { [-1, 1].forEach(function (s) { fn(s); }); }
/* A smooth tapered tail: a tube along a curve through the points (in the parent's space),
   radius r0 at the root and r1 at the tip, with a rounded tip. tipK colours the last part. */
function taperTube(b, parent, k, tipK, pts, r0, r1, tipFrom) {
  var curve = new T.CatmullRomCurve3(pts.map(function (p) { return new T.Vector3(p[0], p[1], p[2]); }));
  var segs = b.low || b.block ? 10 : 36, ring = b.low ? 6 : b.block ? 4 : 16;
  var piece = function (a0, a1, grow) {
    var fr = curve.computeFrenetFrames(segs, false), pos = [], idx = [], i, j;
    for (i = 0; i <= segs; i++) {
      var t = a0 + (a1 - a0) * i / segs, c = curve.getPointAt(t);
      var f = fr.normals[Math.round(t * segs)], bn = fr.binormals[Math.round(t * segs)];
      var r = (r0 + (r1 - r0) * t) * Math.pow(Math.max(0, 1 - Math.pow(Math.max(0, (t - .86) / .14), 4)), .5) * grow;
      for (j = 0; j < ring; j++) {
        var a = j / ring * PI * 2, ca = Math.cos(a) * r, sa = Math.sin(a) * r;
        pos.push(c.x + f.x * ca + bn.x * sa, c.y + f.y * ca + bn.y * sa, c.z + f.z * ca + bn.z * sa);
      }
    }
    for (i = 0; i < segs; i++) for (j = 0; j < ring; j++) {
      var q = i * ring + j, q1 = i * ring + (j + 1) % ring;
      idx.push(q, q1, q + ring, q1, q1 + ring, q + ring);
    }
    var g = new T.BufferGeometry();
    g.setAttribute('position', new T.Float32BufferAttribute(pos, 3)); g.setIndex(idx); g.computeVertexNormals();
    return g;
  };
  b.add(parent, piece(0, 1, 1), k);
  if (tipK) b.add(parent, piece(tipFrom || .72, 1, 1.03), tipK);
}
function tail(b, fig, k, tipK, pts, r0, r1, tipFrom) { taperTube(b, fig.body, k, tipK, pts, r0, r1, tipFrom); }

/* A surface of revolution whose profile may change around the axis: fn(t, a) gives [radius, y]
   for t from 0 (bottom) to 1 (top) and angle a. Used for wavy hems and scalloped rims. */
function revolve(b, fn, steps, seg) {
  steps = b.low ? Math.max(5, steps / 5 | 0) : b.block ? Math.max(5, steps / 4 | 0) : steps; seg = b.low ? Math.max(8, seg / 5 | 0) : b.block ? 8 : seg;
  var pos = [], idx = [], i, j;
  for (i = 0; i <= steps; i++) for (j = 0; j <= seg; j++) {
    var a = j / seg * PI * 2, q = fn(i / steps, a);
    pos.push(q[0] * Math.sin(a), q[1], q[0] * Math.cos(a));
  }
  for (i = 0; i < steps; i++) for (j = 0; j < seg; j++) {
    var p = i * (seg + 1) + j;
    idx.push(p, p + 1, p + seg + 1, p + 1, p + seg + 2, p + seg + 1);
  }
  var g = new T.BufferGeometry();
  g.setAttribute('position', new T.Float32BufferAttribute(pos, 3)); g.setIndex(idx); g.computeVertexNormals();
  var n = g.attributes.normal, v = new T.Vector3();
  for (i = 0; i <= steps; i++) {
    var p0 = i * (seg + 1), p1 = p0 + seg;
    v.set(n.getX(p0) + n.getX(p1), n.getY(p0) + n.getY(p1), n.getZ(p0) + n.getZ(p1)).normalize();
    n.setXYZ(p0, v.x, v.y, v.z); n.setXYZ(p1, v.x, v.y, v.z);
    if (Math.abs(pos[p0 * 3]) + Math.abs(pos[p0 * 3 + 2]) < 1e-4) for (j = 0; j <= seg; j++) n.setXYZ(p0 + j, 0, pos[p0 * 3 + 1] > 0 ? 1 : -1, 0);
  }
  return g;
}
/* A patch laid on the surface of target meshes, like a decal: seen from origin (in the parent's
   space) towards yaw/pitch, ru by rv degrees across, lifted off by off. shape(a) can bend the outline. */
function decal(b, parent, targets, k, origin, yaw, pitch, ru, rv, off, shape) {
  parent.updateMatrixWorld(true);
  var o = parent.localToWorld(new T.Vector3(origin[0], origin[1], origin[2]));
  var R = 10, N = 48, pos = [], idx = [], i, j, last = 1, lift = (off == null ? .008 : off) + (b.low ? .025 : 0);
  var pt = function (u, v) {
    var y = (yaw + u) * PI / 180, p = (pitch + v) * PI / 180;
    var d = new T.Vector3(Math.sin(y) * Math.cos(p), Math.sin(p), Math.cos(y) * Math.cos(p));
    ray.set(o.clone().addScaledVector(d, 9), d.clone().negate());
    var h = ray.intersectObjects(targets, false)[0];
    if (h) last = h.point.distanceTo(o);
    var q = o.clone().addScaledVector(d, last + lift);
    return parent.worldToLocal(q);
  };
  var c = pt(0, 0), c0 = last; pos.push(c.x, c.y, c.z);
  for (i = 1; i <= R; i++) for (j = 0; j < N; j++) {
    if (j === 0) last = c0;
    var a = j / N * PI * 2, f = i / R * (shape ? shape(a) : 1), q = pt(Math.cos(a) * ru * f, Math.sin(a) * rv * f);
    pos.push(q.x, q.y, q.z);
  }
  for (j = 0; j < N; j++) idx.push(0, 1 + j, 1 + (j + 1) % N);
  for (i = 1; i < R; i++) for (j = 0; j < N; j++) {
    var p0 = 1 + (i - 1) * N + j, p1 = 1 + (i - 1) * N + (j + 1) % N;
    idx.push(p0, p0 + N, p1, p1, p0 + N, p1 + N);
  }
  var g = new T.BufferGeometry();
  g.setAttribute('position', new T.Float32BufferAttribute(pos, 3)); g.setIndex(idx); g.computeVertexNormals();
  b._patch = true; var dm = b.add(parent, g, k); b._patch = false;
  return dm;
}
/* Flat parts for wings, fins and frills, each a separate part that can be hinged.
   outline(pts, n, closed): a smooth curve through [[x,y],...] as n Vector2 points.
   flat(b, parent, k, pts, o): a sheet in the xy plane cut to that outline. o.scale and o.origin
   shrink it towards a point (for patterns laid inside it), o.hole = scale of a hole cut out of it,
   o.z lifts it, o.depth > 0 gives it thickness and an outline, o.bend(x, y) curves it (z offset),
   o.opacity makes it see-through, o.sharp keeps the points as a plain polygon, o.rot / o.pos place it.
   tube(b, parent, k, pts, r, closed): a thin round tube through [[x,y,z],...] (veins, rims, feelers). */
function outline(pts, n, closed) {
  var c = new T.CatmullRomCurve3(pts.map(function (p) { return new T.Vector3(p[0], p[1], 0); }), closed !== false, 'centripetal');
  var q = c.getSpacedPoints(n);
  if (closed !== false) q = q.slice(0, n);
  return q.map(function (v) { return new T.Vector2(v.x, v.y); });
}
/* Split long triangles (in xy) so a bend follows the curve; without it, stacked layers sag
   differently across big triangles and show through each other. */
function tess(geo, maxL) {
  if (geo.index) geo = geo.toNonIndexed();
  var names = Object.keys(geo.attributes), m2 = maxL * maxL;
  for (var it = 0; it < 6; it++) {
    var A = names.map(function (n) { return geo.attributes[n]; }), out = names.map(function () { return []; });
    var P = geo.attributes.position, n = P.count, split = false;
    var d2 = function (i, j) { var dx = P.getX(i) - P.getX(j), dy = P.getY(i) - P.getY(j); return dx * dx + dy * dy; };
    for (var t = 0; t < n; t += 3) {
      var big = Math.max(d2(t, t + 1), d2(t + 1, t + 2), d2(t + 2, t)) > m2;
      A.forEach(function (a, k) {
        var s = a.itemSize, v = function (i) { var r = []; for (var c = 0; c < s; c++) r.push(a.array[i * s + c]); return r; };
        var p0 = v(t), p1 = v(t + 1), p2 = v(t + 2);
        if (!big) { out[k].push.apply(out[k], p0.concat(p1, p2)); return; }
        var mid = function (x, y) { return x.map(function (q, c) { return (q + y[c]) / 2; }); };
        var a01 = mid(p0, p1), a12 = mid(p1, p2), a20 = mid(p2, p0);
        out[k].push.apply(out[k], [].concat(p0, a01, a20, a01, p1, a12, a20, a12, p2, a01, a12, a20));
      });
      if (big) split = true;
    }
    if (!split) break;
    var g = new T.BufferGeometry();
    names.forEach(function (nm, k) { g.setAttribute(nm, new T.Float32BufferAttribute(out[k], A[k].itemSize)); });
    geo.dispose(); geo = g;
  }
  return geo;
}
function bendGeo(geo, fn) {
  var p = geo.attributes.position, nm = geo.attributes.normal, e = .01;
  for (var i = 0; i < p.count; i++) {
    var x = p.getX(i), y = p.getY(i), gx = (fn(x + e, y) - fn(x - e, y)) / (2 * e), gy = (fn(x, y + e) - fn(x, y - e)) / (2 * e);
    p.setZ(i, p.getZ(i) + fn(x, y));
    if (nm) { var v = new T.Vector3(nm.getX(i) - nm.getZ(i) * gx, nm.getY(i) - nm.getZ(i) * gy, nm.getZ(i)).normalize(); nm.setXYZ(i, v.x, v.y, v.z); }
  }
  p.needsUpdate = true; if (nm) nm.needsUpdate = true;
  geo.computeBoundingSphere();
}
function seeThrough(b, k, op) {
  var key = 'see:' + k + ':' + op;
  if (b.mats[key]) return b.mats[key];
  var src = b.mat(k), m = src.clone();
  m.onBeforeCompile = src.onBeforeCompile; m.customProgramCacheKey = src.customProgramCacheKey;
  m.transparent = true; m.opacity = op * (src.opacity == null ? 1 : src.opacity); m.depthWrite = false; m.side = T.DoubleSide;
  return (b.mats[key] = m);
}
function flat(b, parent, k, pts, o) {
  o = o || {};
  var n = b.low ? 16 : b.block ? 12 : 72, sc = o.scale == null ? 1 : o.scale, org = o.origin || [0, 0];
  var P = (o.sharp ? pts.map(function (q) { return new T.Vector2(q[0], q[1]); }) : outline(pts, n)).map(function (v) { return new T.Vector2(org[0] + (v.x - org[0]) * sc, org[1] + (v.y - org[1]) * sc); });
  var shape = new T.Shape(P);
  if (o.hole) shape.holes.push(new T.Path(P.map(function (v) { return new T.Vector2(org[0] + (v.x - org[0]) * o.hole, org[1] + (v.y - org[1]) * o.hole); }).reverse()));
  var geo;
  if (o.depth) {
    geo = new T.ExtrudeGeometry(shape, { depth: o.depth, bevelEnabled: true, bevelThickness: o.depth * .6, bevelSize: o.depth * .5, bevelSegments: b.low ? 1 : 2, curveSegments: 1 });
    geo.translate(0, 0, -o.depth / 2);
  } else geo = new T.ShapeGeometry(shape);
  if (o.z) geo.translate(0, 0, o.z);
  if (o.bend) { geo = tess(geo, b.low || b.block ? .6 : .3); bendGeo(geo, o.bend); }
  var m, was = b.noLine;
  if (!o.depth || o.line === false) b.noLine = true;
  if (o.opacity != null) { m = new T.Mesh(geo, seeThrough(b, k, o.opacity)); parent.add(m); }
  else {
    m = b.add(parent, geo, o.depth ? k : '2:' + k);
    /* flat sheets mirror the light panels as hard patches, so they get a matte copy of the material */
    var src = m.material;
    if (src.roughness != null && src.roughness < .85) {
      var mk = 'matte:' + (o.depth ? k : '2:' + k), mm = b.mats[mk];
      if (!mm) {
        mm = b.mats[mk] = src.clone();
        mm.onBeforeCompile = src.onBeforeCompile; mm.customProgramCacheKey = src.customProgramCacheKey;
        mm.roughness = .9; if (mm.envMapIntensity != null) mm.envMapIntensity *= .5;
        if (mm.clearcoat) mm.clearcoatRoughness = .6;
      }
      m.material = mm;
    }
  }
  b.noLine = was;
  if (o.pos) m.position.fromArray(o.pos);
  if (o.rot) m.rotation.set(o.rot[0], o.rot[1], o.rot[2]);
  return m;
}
function tube(b, parent, k, pts, r, closed, bend) {
  var c = new T.CatmullRomCurve3(pts.map(function (p) { return new T.Vector3(p[0], p[1], p[2] || 0); }), !!closed, 'centripetal');
  var geo = new T.TubeGeometry(c, b.low ? 12 : 48, r, b.low ? 4 : 8, !!closed);
  if (bend) bendGeo(geo, bend);
  var was = b.noLine; b.noLine = true;
  var m = b.add(parent, geo, k);
  if (!closed) [0, 1].forEach(function (t) { var q = c.getPoint(t); if (bend) q.z += bend(q.x, q.y); b.add(parent, b.sph(), k, [q.x, q.y, q.z], r); });
  b.noLine = was;
  return m;
}

/* A soft scarf round the neck with one short end hanging at the front. */
function scarf(b, fig, k, side) {
  var y = fig.bodyH * .8, r = fig.bodyR(.8) * 1.0, s = side || 1;
  b.add(fig.body, new T.TorusGeometry(r, .1, b.low ? 5 : 14, b.low ? 10 : 40), k, [0, y, 0], [1, 1, 1.25 * fig.bodyD], [PI / 2, 0, 0]);
  b.add(fig.body, b.cap(.085, .28), k, [s * r * .5, y - .2, r * fig.bodyD + .04], [1.25, 1, .55], [.25, 0, s * .12]);
}

/* A belly or chest patch laid on the front of the body. */
function belly(b, f, k, y, ru, rv) { return decal(b, f.body, [f.bodyMesh], k, [0, y, 0], 0, 0, ru, rv, .008); }
/* A flat plate or spike standing on a surface point p along the normal n, sunk a little. */
function plate(b, parent, k, p, n, h, w) {
  var v = new T.Vector3(n[0], n[1], n[2]).normalize();
  var m = b.add(parent, b.cone(h * .5, h), k, [p[0] - v.x * .06, p[1] - v.y * .06, p[2] - v.z * .06], [w || .5, 1, 1]);
  m.quaternion.setFromUnitVectors(new T.Vector3(0, 1, 0), v);
  return m;
}

/* The bee. Every extra part hangs from its own group with the pivot at the joint (f.parts.wings,
   f.parts.feelers), so it can be moved alone. Kinds are variants (f.opt); the accessory is separate
   and goes with any kind. */
var BEE = {
  cfg: { head: { r: [1.02, .94, .95] }, body: { wb: .68, wt: .5, h: .92 }, arm: { col: 'a', hand: 'b', r: .11 }, leg: { col: 'b', r: .1, len: .24, foot: 'b' },
    face: { eye: 'oval', eyeS: 1.08, eyeX: 23, eyeY: -4, mouth: 'open', mouthS: .85, mouthY: -25, blush: true } },
  fore: [[0, 0], [.3, .3], [.72, .62], [1.12, .8], [1.36, .74], [1.36, .52], [1.08, .26], [.55, .06]],
  hind: [[0, 0], [.42, -.02], [.8, -.12], [.94, -.3], [.78, -.44], [.42, -.34], [.12, -.14]],
  variants: [
    { id: 'own', name: 'Own colours', note: 'A round bee in the assistant’s two colours, two clean stripes.', opt: {} },
    { id: 'honey', name: 'Honey bee', note: 'Amber and slim, with three thin brown stripes and long narrow wings.', colors: [0xF2B33D, 0x3B2A20],
      cfg: { head: { r: [.96, .92, .92] }, body: { wb: .54, wt: .42, h: 1.08 }, leg: { len: .26 } },
      opt: { stripes: [[.13, .23], [.34, .44], [.55, .65]], wingTint: 0xFFF1D6, wingS: 1.05, open: .5,
        fore: [[0, 0], [.35, .24], [.8, .46], [1.32, .6], [1.6, .54], [1.52, .38], [1.05, .18], [.5, .04]],
        hind: [[0, 0], [.5, -.03], [.98, -.12], [1.1, -.24], [.84, -.3], [.4, -.2]] } },
    { id: 'bumble', name: 'Bumblebee', note: 'Round and fuzzy, one broad black band, a yellow ruff and a white tail.', colors: [0xFFD23F, 0x24242C],
      cfg: { head: { r: [1.04, .94, .96] }, body: { wb: .8, wt: .58, h: .88 }, arm: { r: .12 }, leg: { len: .2, r: .11 } },
      opt: { stripes: [[.28, .5], [.02, .2, 'w']], collar: 'a', stinger: false, wingS: 1.05,
        fore: [[0, 0], [.3, .3], [.62, .56], [.88, .62], [.98, .44], [.78, .18], [.36, .03]],
        hind: [[0, 0], [.36, -.02], [.62, -.12], [.64, -.3], [.4, -.3], [.12, -.12]] } },
    { id: 'redtail', name: 'Red-tailed bumblebee', note: 'A soft black bumblebee with a pale face and a bright red-orange tail.', colors: [0x2E2D38, 0xF0602E],
      cfg: { head: { r: [1.04, .94, .96] }, body: { wb: .8, wt: .58, h: .88 }, arm: { r: .12, hand: 'a' }, leg: { len: .2, r: .11, col: 'a', foot: 'a' } },
      opt: { face: 0xF3D8C4, stripes: [[.02, .34]], collar: 'a', stinger: false, wingS: 1.05, feelerK: 0x4A4A5A, rim: 0x8A93A8,
        fore: [[0, 0], [.3, .3], [.62, .56], [.88, .62], [.98, .44], [.78, .18], [.36, .03]],
        hind: [[0, 0], [.36, -.02], [.62, -.12], [.64, -.3], [.4, -.3], [.12, -.12]] } },
    { id: 'carpenter', name: 'Carpenter bee', note: 'Glossy black with a pale face, no stripes, and dark blue-violet wings.', colors: [0x2A2A34, 0x6E5BE8],
      cfg: { body: { wb: .62, wt: .48, h: 1.0 }, arm: { hand: 'a' }, leg: { col: 'a', foot: 'a' } },
      opt: { face: 0xD6D0EE, stripes: [], wingTint: 0x6E5BE8, wingOp: .62, rim: 0x4B3DB8, feelerK: 0x4A4A5A, wingS: 1.15 } },
    { id: 'orchid', name: 'Orchid bee', note: 'Shining metallic green with fine teal bands and a long body.', colors: [0x2CC98C, 0x147C8C],
      cfg: { body: { wb: .58, wt: .46, h: 1.04 }, arm: { hand: 'b' }, leg: { foot: 'b' } },
      opt: { stripes: [[.18, .26], [.38, .46], [.58, .66]], wingTint: 0xE8FFF2, wingS: 1.1 } },
    { id: 'blueband', name: 'Blue-banded bee', note: 'A dark bee with a pale face and four bright blue bands.', colors: [0x34343F, 0x56C8F5],
      cfg: { body: { wb: .6, wt: .46, h: 1.0 }, arm: { hand: 'a' }, leg: { col: 'a', foot: 'a' } },
      opt: { face: 0xD2E8F2, stripes: [[.1, .18], [.28, .36], [.46, .54], [.64, .72]], feelerK: 0x4A4A5A, rim: 0x8A93A8 } }
  ],
  accessories: [
    { id: 'none', name: 'None' }, { id: 'flower', name: 'Flower on the head' }, { id: 'crown', name: 'Tiny crown' },
    { id: 'scarf', name: 'Scarf' }, { id: 'pollen', name: 'Pollen baskets' }
  ],
  /* a clear wing: a tinted see-through pane, a darker rim and two veins */
  wing: function (b, parent, pts, sc, rimK, veins, tint, op) {
    var P = pts.map(function (p) { return [p[0] * sc, p[1] * sc]; }), bend = function (x) { return -.08 * x * x; };
    flat(b, parent, tint || 0xD4EBFF, P, { opacity: op || (b.style === 'flat' || b.style === 'toon' ? .6 : .5), bend: bend });
    tube(b, parent, rimK, P.map(function (p) { return [p[0], p[1], 0]; }), .022, true, bend);
    (veins || []).forEach(function (v) { tube(b, parent, rimK, v.map(function (p) { return [p[0] * sc, p[1] * sc, 0]; }), .012, false, bend); });
  },
  accessory: function (b, f, kind) {
    var H = f.head, L = f.cfg.leg, g;
    if (kind === 'flower') {
      g = new T.Group(); g.position.set(-.56, .68, .34); g.rotation.set(-.3, -.5, .55); g.scale.setScalar(1.35); H.add(g);
      for (var i = 0; i < 5; i++) { var a = i / 5 * PI * 2; b.add(g, b.sph(), 0xFF8FB0, [Math.cos(a) * .15, Math.sin(a) * .15, 0], [.12, .12, .05]); }
      b.add(g, b.sph(), 0xFFD84A, [0, 0, .03], [.08, .08, .05]);
    } else if (kind === 'crown') {
      g = new T.Group(); g.position.set(0, .87, -.16); g.rotation.set(-.18, 0, -.08); g.scale.setScalar(.85); H.add(g);
      b.add(g, b.cyl(.28, .14), 0xF5B82E, [0, .07, 0]);
      for (var j = 0; j < 5; j++) { var c = j / 5 * PI * 2 + .3; b.add(g, b.cone(.075, .18), 0xF5B82E, [Math.sin(c) * .25, .13, Math.cos(c) * .25]); b.add(g, b.sph(), 0xF5B82E, [Math.sin(c) * .25, .32, Math.cos(c) * .25], .04); }
      b.add(g, b.sph(), 0xFF5A7A, [0, .08, .29], [.05, .05, .03]);
    } else if (kind === 'scarf') {
      scarf(b, f, 0xF06A8A, -1);
    } else if (kind === 'pollen') {
      [-1, 1].forEach(function (s) { b.add(f.root, b.sph(), 0xFFA531, [s * (L.gap + L.r * 1.1), L.r * .8 + L.len * .6, .06], [.15, .17, .15]); });
    }
  },
  build: function (b, f, o) {
    var h = f.bodyH, rB = f.bodyR, D = f.bodyD, B = f.body, H = f.head;
    var rim = o.rim || mix(b.colors[1], 0x9FB4D0, .55).getHex(), fk = o.feelerK || 'b';
    f.parts = { wings: [], feelers: [] };
    (o.stripes || [[.17, .33], [.47, .62]]).forEach(function (q) {
      b.add(B, revolve(b, function (t) { var u = q[0] + (q[1] - q[0]) * t; return [rB(u) + .014 * Math.pow(Math.sin(PI * t), .3), u * h]; }, 10, 48), q[2] || 'b', null, [1, 1, D]);
    });
    [-1, 1].forEach(function (s) {
      /* feeler: a slender stalk that curls out at the tip, round knob on the end */
      var fg = new T.Group(); fg.position.set(s * .3, .8, .2); fg.rotation.z = -s * .12; H.add(fg); f.parts.feelers.push(fg);
      var fp = [[0, 0, 0], [s * .06, .28, .05], [s * .18, .52, .08], [s * .36, .62, .06]];
      tube(b, fg, fk, fp, .035, false);
      b.add(fg, b.sph(), fk, fp[fp.length - 1], .095);
      /* wings: one hinge per side at the back, the fore and hind wing each on its own pivot */
      var hg = new T.Group(), ty = o.wingT || .72;
      hg.position.set(s * .1, ty * h, -rB(ty) * D * .8); B.add(hg); hg.userData.s = s; f.parts.wings.push(hg);
      var fw = new T.Group(); fw.rotation.set(-.3, 0, s * .05); hg.add(fw);
      var hw = new T.Group(); hw.position.z = -.03; hw.rotation.set(.15, 0, -s * .05); hg.add(hw);
      var mir = function (pts) { return pts.map(function (p) { return [s * p[0], p[1]]; }); };
      BEE.wing(b, fw, mir(o.fore || BEE.fore), o.wingS || 1.15, rim, [[[0, 0], [s * .62, .42], [s * 1.12, .62]], [[s * .4, .16], [s * .95, .38]]], o.wingTint, o.wingOp);
      BEE.wing(b, hw, mir(o.hind || BEE.hind), o.wingS || 1.15, rim, [[[0, 0], [s * .5, -.14], [s * .78, -.28]]], o.wingTint, o.wingOp);
      /* a small rounded joint where the wings meet the back */
      b.add(hg, b.sph(), 'a', [0, 0, .02], [.1, .1, .08]);
    });
    if (o.collar) {
      for (var i = 0; i < 18; i++) { var a = i / 18 * PI * 2, r = rB(.8) * .98; b.add(B, b.sph(), o.collar, [Math.sin(a) * r, .8 * h - (i % 2) * .05, Math.cos(a) * r * D], [.2, .17, .2]); }
    }
    if (o.stinger !== false) b.add(B, b.cone(.075, .17), 'b', [0, .2 * h, -rB(.2) * D + .04], null, [-2.1, 0, 0]);
    BEE.accessory(b, f, f.accessory);
    var base = o.open == null ? .42 : o.open;
    f.tick = function (t, still) {
      var buzz = still ? 0 : .05 * Math.sin(t * 2.4) + .2 * Math.pow(Math.max(0, Math.sin(t * .8)), 8) * Math.sin(t * 38);
      f.parts.wings.forEach(function (g) { g.rotation.y = g.userData.s * (base + buzz); });
      f.parts.feelers.forEach(function (g, i) { g.rotation.x = still ? 0 : .06 * Math.sin(t * 1.7 + i); });
    };
  }
};

var DESIGNS = [
  { id: 'drop', name: 'Drop', note: 'The drop from the logo, come to life.', colors: [0x3BA7F5, 0xBFF4EE],
    cfg: { head: { shape: 'drop', r: [1, .9, .95] }, arm: { hand: 'b' }, neck: .93, face: { eyeX: 15, eyeLift: -.045, eyeY: -15, mouthY: -30 } },
    extra: function (b, f) { b.add(f.body, b.sph(), 'b', [0, .79, 0], [.5, .13, .44]); } },

  { id: 'kid', name: 'Kid', note: 'A small person with swept hair, a ponytail and a hoodie.', colors: [0x5B6CF0, 0xFFB84D],
    cfg: { head: { col: 'c' }, body: { col: 'b' }, arm: { col: 'b', hand: 'c' }, leg: { col: 'a', foot: 'w' }, face: { eye: 'sparkle', eyeS: .9, eyeY: -10, mouthY: -28 } },
    extra: function (b, f) {
      var H = 0x8A5A3A, h = f.head;
      var capG = b.low ? new T.SphereGeometry(1, 9, 5, 0, PI * 2, 0, 1.62) : new T.SphereGeometry(1, 48, 24, 0, PI * 2, 0, 1.62);
      b.add(h, capG, H, [0, .03, -.02], [1.07, 1.06, 1.06], [-.72, 0, 0]);
      taperTube(b, h, H, null, [[-.3, .92, .2], [-.08, .86, .58], [.22, .62, .86], [.46, .32, .9]], .22, .07);
      taperTube(b, h, H, null, [[-.45, .82, .35], [-.42, .66, .7], [-.28, .42, .92], [-.12, .26, 1.0]], .19, .06);
      taperTube(b, h, H, null, [[-.72, .62, .38], [-.88, .36, .46], [-.92, .02, .44]], .17, .06);
      taperTube(b, h, H, null, [[.74, .58, .3], [.9, .3, .36], [.93, .02, .32]], .15, .06);
      taperTube(b, h, H, null, [[0, .96, -.1], [.04, 1.28, -.04], [.24, 1.4, .04], [.38, 1.27, .1]], .1, .04);
      b.add(h, b.sph(), 'a', [0, .5, -1.0], [.15, .15, .1]);
      taperTube(b, h, H, null, [[0, .52, -.9], [0, .5, -1.18], [.04, .28, -1.34], [.1, .04, -1.3]], .2, .1);
      ears(b, f, function (s) { b.add(h, b.sph(), 'c', [s * .97, -.06, 0], [.12, .17, .13]); });
      b.add(f.body, new T.TorusGeometry(.4, .1, b.low ? 5 : 12, b.low ? 10 : 36), 'b', [0, .86, -.05], [1, 1, .9], [PI / 2, 0, 0]);
      b.add(f.body, b.sph(), 'w', [-.1, .7, .36], .035); b.add(f.body, b.sph(), 'w', [.1, .7, .36], .035);
    } },

  { id: 'onesie', name: 'Onesie', note: 'A mint suit with a face window and two small horns.', colors: [0x5EC79C, 0xFFF0C8],
    cfg: { leg: { foot: 'a' }, face: { eye: 'oval', eyeX: 19, eyeY: -7, mouthY: -24, eyeS: .9 } },
    pre: function (b, f) {
      f.faceOn = [decal(b, f.head, [f.headMesh], 'c', [0, 0, 0], 0, -8, 41, 37, .006)];
      ears(b, f, function (s) { b.add(f.head, b.cone(.15, .3), 'b', [s * .4, .8, 0], [1, 1, .9], [0, 0, -s * .35]); });
    },
    extra: function (b, f) { belly(b, f, 'b', .36, 30, 28); b.add(f.body, b.sph(), 'b', [0, .2, -.6], .13); } },

  { id: 'cat', name: 'Cat', note: 'Small pointed ears, tabby stripes and a curled tail.', colors: [0xF6A04D, 0xFFE3C2],
    cfg: { head: { r: [1.08, .9, .95] }, arm: { hand: 'b' }, leg: { foot: 'b' }, face: { mouth: 'cat', eyeX: 22, eyeS: 1.08, mouthS: 1.25, mouthY: -21 } },
    pre: function (b, f) {
      var dk = mix(f.b.colors[0], 0x7a2c00, .35).getHex();
      [-15, 0, 15].forEach(function (y, i) { decal(b, f.head, [f.headMesh], dk, [0, 0, 0], y, i === 1 ? 50 : 46, 3.2, 12, .006); });
      decal(b, f.head, [f.headMesh], 'b', [0, 0, 0], 0, -25, 22, 13, .006);
    },
    extra: function (b, f) {
      ears(b, f, function (s) { b.add(f.head, b.cone(.3, .5), 'a', [s * .58, .55, 0], [1, 1, .55], [0, 0, -s * .32]); b.add(f.head, b.cone(.17, .32), 'n', [s * .59, .6, .1], [1, 1, .35], [0, 0, -s * .32]); });
      tail(b, f, 'a', 'b', [[0, .23, -.36], [.12, .26, -.72], [.38, .44, -.92], [.5, .78, -.86], [.36, 1.0, -.76]], .1, .08, .8);
      belly(b, f, 'b', .34, 26, 26);
    } },

  { id: 'bunny', name: 'Bunny', note: 'A lop-eared rabbit with soft ears hanging by its cheeks.', colors: [0xEDB088, 0xF79BB2],
    cfg: { head: { r: [1, .92, .95] }, face: { eye: 'sparkle', eyeS: .95, mouth: 'tiny', mouthS: 1.3, eyeX: 21, eyeY: -4, mouthY: -22 } },
    extra: function (b, f) {
      ears(b, f, function (s) {
        taperTube(b, f.head, 'a', null, [[s * .28, .82, -.05], [s * .72, .9, -.06], [s * 1.0, .52, -.04], [s * 1.06, -.05, -.02], [s * 1.0, -.5, 0]], .15, .21);
        b.add(f.head, b.cap(.12, .42), 'b', [s * 1.02, -.18, .13], [1, 1, .3], [-.05, 0, s * .08]);
      });
      b.add(f.body, b.sph(), 'w', [0, .22, -.58], .17);
      belly(b, f, 'w', .36, 28, 26);
      b.add(f.head, b.sph(), 'n', [0, -.17, .92], [.065, .045, .03]);
      [-1, 1].forEach(function (s) { b.add(f.head, b.sph(), 'w', [s * .03, -.41, .85], [.028, .04, .02]); });
    } },

  { id: 'bear', name: 'Bear', note: 'A slate-blue bear with a pale muzzle and a mustard scarf.', colors: [0x7E90B6, 0xF2A93B],
    cfg: { body: { wb: .72, wt: .5 }, leg: { foot: 0x56658A }, face: { eye: 'oval', eyeS: 1.15, eyeX: 24, eyeY: 2, mouth: 'tiny', mouthY: -24, mouthS: 1.15, blush: true } },
    pre: function (b, f) {
      ears(b, f, function (s) { b.add(f.head, b.sph(), 'a', [s * .72, .68, 0], [.3, .3, .2]); b.add(f.head, b.sph(), 0xF7E3C2, [s * .72, .68, .1], [.17, .17, .14]); });
      f.mouthOn = [b.add(f.head, b.sph(), 0xF7E3C2, [0, -.22, .74], [.36, .27, .26])];
    },
    extra: function (b, f) {
      b.add(f.head, b.sph(), 'D', [0, -.17, 1.0], [.08, .055, .04]);
      belly(b, f, 0xF7E3C2, .32, 30, 24);
      scarf(b, f, 'b', -1);
    } },

  { id: 'fox', name: 'Fox', note: 'Tall ears, a pointed muzzle and a big brush tail.', colors: [0xF2733B, 0xFFF3E6],
    cfg: { head: { r: [1.04, .9, .95] }, arm: { hand: 0x6B3A2A }, leg: { foot: 0x6B3A2A }, face: { eye: 'oval', eyeX: 25, eyeY: 5, mouth: 'tiny', mouthY: -26, mouthS: 1.1, blush: false } },
    pre: function (b, f) {
      decal(b, f.head, [f.headMesh], 'b', [0, 0, 0], 0, -35, 36, 17, .006, function (a) { return 1 + .45 * Math.pow(Math.abs(Math.cos(a)), 6) - .1 * Math.max(0, Math.sin(a)); });
      f.mouthOn = [b.add(f.head, b.sph(), 'b', [0, -.3, .74], [.28, .22, .42])];
    },
    extra: function (b, f) {
      ears(b, f, function (s) {
        b.add(f.head, b.cone(.4, .86), 'a', [s * .54, .5, -.05], [1, 1, .5], [0, 0, -s * .3]);
        b.add(f.head, b.cone(.24, .58), 0x6B3A2A, [s * .55, .56, .1], [1, 1, .3], [0, 0, -s * .3]);
      });
      b.add(f.head, b.sph(), 'D', [0, -.24, 1.15], [.07, .05, .05]);
      tail(b, f, 'a', 'b', [[-.08, .26, -.36], [-.5, .2, -.55], [-1.0, .5, -.42], [-1.15, 1.25, -.22]], .14, .34, .78);
      belly(b, f, 'b', .36, 26, 26);
    } },

  { id: 'robot', name: 'Robot', note: 'A screen for a face, a carry handle and a bright case.', colors: [0x4D9FF0, 0x2FD3C0],
    cfg: { head: { shape: 'super', e: .55, r: [1.05, .86, .9], col: 'a' }, body: { shape: 'super', e: .6, h: .95, wb: .6, d: .8, col: 'a' }, arm: { col: 0x5F6E86, hand: 0x5F6E86 }, leg: { col: 0x5F6E86, foot: 'b' },
      face: { eye: 'screen', mouth: 'screen', eyeX: 17, eyeY: 2, mouthY: -16, blush: false } },
    pre: function (b, f) {
      b.add(f.head, b.sup(.5), 0xE8EDF4, [0, -.02, .79], [.92, .68, .12]);
      f.faceOn = [b.add(f.head, b.sup(.5), 'k', [0, -.02, .83], [.82, .58, .12])];
    },
    extra: function (b, f) {
      b.add(f.head, new T.TorusGeometry(.36, .065, b.low ? 5 : 12, b.low ? 8 : 30, PI), 'b', [0, .72, 0]);
      ears(b, f, function (s) { b.add(f.head, b.cyl(.17, .1), 0x5F6E86, [s * 1.05, -.02, 0], null, [0, 0, PI / 2]); });
      b.add(f.body, b.sph(), 'b', [0, .55, .47], [.1, .1, .05]);
      b.add(f.body, b.sup(.5), 0xE8EDF4, [0, .5, -.47], [.28, .22, .06]);
    } },

  { id: 'sprout', name: 'Sprout', note: 'A green bud with two big leaves, walking in a clay pot.', colors: [0xA6D86C, 0x3C9A4E],
    cfg: { head: { shape: 'drop', r: [1, .74, .95], col: 'a' }, body: { wb: .46, wt: .52, h: .9, col: 0xD8744A }, arm: { col: 'a', hand: 'a' }, leg: { col: 0xB95E3A, foot: 0xB95E3A },
      face: { eye: 'happy', mouth: 'open', eyeX: 22, eyeY: -10, mouthY: -30 } },
    extra: function (b, f) {
      f.bodyMesh.visible = false;
      var pts = [[.001, 0], [.3, 0], [.37, .03], [.4, .08], [.5, .6], [.58, .62], [.63, .66], [.64, .84], [.6, .88], [.5, .88], [.001, .86]];
      b.add(f.body, new T.LatheGeometry(pts.map(function (p) { return new T.Vector2(p[0], p[1]); }), b.low ? 8 : 40), 0xD8744A, null, [1, 1, .92]);
      var tip = 1.62 * .74 - .08;
      b.add(f.head, b.cap(.05, .14), 'b', [0, tip + .08, 0]);
      [-1, 1].forEach(function (s) {
        var a = .55, x = s * Math.cos(a) * .5, c = [x * Math.cos(.5), tip + .2 + Math.sin(a) * .5, -x * Math.sin(.5)];
        b.add(f.head, b.sph(), 'b', c, [.56, .13, .3], [0, .5, s * a]);
      });
    } },

  { id: 'mushroom', name: 'Mushroom', note: 'A broad chestnut cap with a wavy rim, worn like a hat.', colors: [0xB8743E, 0xF4E6CF],
    cfg: { head: { col: 0xF1DFC4, r: [.84, .82, .82] }, body: { col: 0xF1DFC4, wb: .58, wt: .4, h: .9 }, arm: { col: 0xF1DFC4, hand: 0xF1DFC4 }, leg: { col: 0xF1DFC4, foot: 0x8A5530 },
      face: { eye: 'oval', eyeX: 24, eyeY: -14, mouth: 'smile', mouthY: -34 } },
    extra: function (b, f) {
      var R = 1.2, H = 1.0, Y = .24;
      var prof = function (t, a) {
        var p = t * PI / 2, w = Math.pow(1 - t, 4);
        return [(R + .03 * Math.cos(7 * a) * w) * Math.cos(p), Y + H * Math.sin(p) + .045 * Math.cos(7 * a) * w];
      };
      b.add(f.head, revolve(b, prof, 36, 72), 'a');
      b.add(f.head, revolve(b, function (t, a) { var q = prof(0, a); return [.6 + (q[0] - .6) * t, Y + .2 - (.2 - (q[1] - Y)) * t - .005]; }, 8, 72), 'b');
      var dk = mix(f.b.colors[0], 0x3a1a08, .5).getHex();
      b.add(f.head, revolve(b, function (t, a) { var tt = .36 + .05 * Math.cos(5 * a) + t * (.64 - .05 * Math.cos(5 * a)); var q = prof(tt, a); return [q[0] * 1.012, Y + (q[1] - Y) * 1.012 + .004]; }, 20, 72), dk);
    } },

  { id: 'astro', name: 'Astronaut', note: 'A blue suit with pale trim, an amber visor and a big backpack.', colors: [0x3D7FE0, 0xFF9A3D],
    cfg: { head: { r: [1.04, 1, 1] }, body: { wb: .68, wt: .5 }, arm: { hand: 'w' }, leg: { foot: 'w' }, face: { eye: 'screen', mouth: 'screen', eyeX: 18, eyeY: -2, mouthY: -19, blush: false, mouthS: .8 } },
    pre: function (b, f) {
      decal(b, f.head, [f.headMesh], 'w', [0, 0, 0], 0, -4, 48, 40, .006);
      decal(b, f.head, [f.headMesh], 0xF0A22E, [0, 0, 0], 0, -4, 42.5, 34.5, .01);
      f.faceOn = [decal(b, f.head, [f.headMesh], 0x2C2A48, [0, 0, 0], 0, -4, 38, 30, .014)];
      decal(b, f.head, f.faceOn, mix(0x2C2A48, 0xF0A22E, .5).getHex(), [0, 0, 0], -14, 14, 13, 6, .004);
      decal(b, f.head, f.faceOn, 'H', [0, 0, 0], -25, 12, 3.5, 3.5, .006);
    },
    extra: function (b, f) {
      b.add(f.body, b.sup(.6), 'w', [0, .5, -.52], [.44, .42, .24]);
      b.add(f.body, b.sup(.6), 'w', [0, .5, .5], [.24, .15, .08]);
      b.add(f.body, b.sph(), 'b', [-.08, .5, .57], .04); b.add(f.body, b.sph(), 'a', [.08, .5, .57], .04);
      b.add(f.body, new T.TorusGeometry(f.bodyR(.92) * 1.02, .07, b.low ? 5 : 12, b.low ? 10 : 36), 'w', [0, f.bodyH * .9, 0], [1, 1, f.bodyD], [PI / 2, 0, 0]);
      f.arms.forEach(function (g) { b.add(g, new T.TorusGeometry(.13, .05, b.low ? 4 : 10, b.low ? 8 : 24), 'w', [0, -f.cfg.arm.len + .02, 0], null, [PI / 2, 0, 0]); });
    } },

  { id: 'chick', name: 'Bird', note: 'A small garden bird with a crest, a warm breast and white cheeks.', colors: [0x5A92C2, 0xFF9E58],
    cfg: { head: { r: [1, .93, .95] }, body: { wb: .7, wt: .5, h: .9 }, arm: { wing: true, len: .5, r: .17, col: 0x356F9C }, leg: { col: 0xD98A5C, r: .1, len: .22, foot: 0xD98A5C },
      face: { eye: 'dot', eyeS: 1.15, mouth: 'none', eyeX: 23, eyeY: 2, blush: false } },
    pre: function (b, f) {
            [-1, 1].forEach(function (s) { decal(b, f.head, [f.headMesh], 'w', [0, 0, 0], s * 40, -17, 17, 10, .006); });
    },
    extra: function (b, f) {
      b.add(f.head, b.cone(.12, .3), 0x3A3F4C, [0, -.1, .88], [1.2, 1, .9], [PI / 2, 0, 0]);
      belly(b, f, 'b', .4, 36, 34);
      taperTube(b, f.head, 0x356F9C, null, [[0, .8, .1], [0, 1.08, .02], [-.06, 1.3, -.2], [-.04, 1.36, -.42]], .17, .04);
      taperTube(b, f.head, 0x356F9C, null, [[0, .78, -.15], [0, 1.0, -.25], [0, 1.1, -.48]], .12, .03);
      b.add(f.body, b.cone(.24, .52), 0x356F9C, [0, .3, -.5], [1.3, 1, .35], [-1.05, 0, 0]);
    } },

  { id: 'dino', name: 'Dino', note: 'A long snout, a row of back plates and a thick tail.', colors: [0xF2806B, 0xFFE3A8],
    cfg: { head: { r: [1, .92, .98] }, body: { wb: .72, wt: .46 }, leg: { foot: 'a' }, face: { eye: 'oval', eyeX: 27, eyeY: 13, eyeS: 1.05, mouth: 'smile', mouthY: -14, mouthS: 1.1, blush: true } },
    pre: function (b, f) { f.mouthOn = [b.add(f.head, b.sph(), 'a', [0, -.3, .72], [.44, .29, .54])]; },
    extra: function (b, f) {
      b.add(f.head, b.sph(), 'D', [-.11, -.07, 1.12], [.03, .02, .025], [-.6, 0, 0]); b.add(f.head, b.sph(), 'D', [.11, -.07, 1.12], [.03, .02, .025], [-.6, 0, 0]);
      [-8, 22, 52, 82, 112].forEach(function (d, i) {
        var t = d * PI / 180, c = Math.cos(t), s = Math.sin(t);
        plate(b, f.head, 'b', [0, .92 * c, -.98 * s], [0, c / .92, -s / .98], [.34, .38, .38, .34, .3][i]);
      });
      var h = f.bodyH, d = f.bodyD, rB = f.bodyR;
      [.62, .4].forEach(function (t, i) {
        var dr = (rB(t + .01) - rB(t - .01)) / .02;
        plate(b, f.body, 'b', [0, t * h, -rB(t) * d], [0, -d * dr, -h], [.28, .27][i]);
      });
      var pts = [[0, .3, -.3], [0, .26, -.72], [0, .34, -1.08], [0, .56, -1.36]], r0 = .3, r1 = .06;
      tail(b, f, 'a', null, pts, r0, r1);
      var cv = new T.CatmullRomCurve3(pts.map(function (p) { return new T.Vector3(p[0], p[1], p[2]); }));
      [.3, .52, .72].forEach(function (u, i) {
        var p = cv.getPointAt(u), tg = cv.getTangentAt(u), r = r0 + (r1 - r0) * u, n = [0, -tg.z, tg.y];
        if (n[1] < 0) { n[1] = -n[1]; n[2] = -n[2]; }
        var nv = new T.Vector3(0, n[1], n[2]).normalize();
        plate(b, f.body, 'b', [0, p.y + nv.y * r, p.z + nv.z * r], n, [.24, .2, .15][i]);
      });
      belly(b, f, 0xFFDDBE, .3, 26, 22);
    } },

  { id: 'frog', name: 'Tree frog', note: 'Big front eyes, a pale throat and round orange toe pads.', colors: [0x5DBE4A, 0xFF9447],
    cfg: { head: { r: [1.04, .96, .95] }, body: { wb: .68, wt: .48, h: .92 }, arm: { hand: 'a' }, leg: { foot: 'a' },
      face: { eye: 'sparkle', eyeS: 1.18, eyeX: 27, eyeY: 4, mouth: 'wide', mouthS: .9, mouthY: -20, blush: false } },
    pre: function (b, f) {
      decal(b, f.head, [f.headMesh], 0xF6F0C8, [0, 0, 0], 0, -48, 40, 22, .006);
    },
    extra: function (b, f) {
      belly(b, f, 0xF6F0C8, .38, 34, 30);
      var L = f.cfg.leg, A = f.cfg.arm, fz = L.r * .55 + L.r * 1.85 * .85;
      [-1, 1].forEach(function (s) {
        [-1, 0, 1].forEach(function (k) { b.add(f.root, b.sph(), 'b', [s * L.gap + k * L.r * .75, L.r * .55, fz - Math.abs(k) * .05], [.065, .055, .065]); });
        [-1, 1].forEach(function (k) { b.add(f.arms[s < 0 ? 0 : 1], b.sph(), 'b', [k * A.r * .7, -A.len - A.r * 1.1, A.r * .5], .06); });
      });
    } },

  { id: 'ghost', name: 'Ghost', note: 'One soft sheet with a wavy hem and a little wisp.', colors: [0x4FA8E0, 0x88BDEB],
    cfg: { head: { col: 'b', r: [1, 1, .95] }, body: { col: 'b', wb: .6, wt: .5, h: .8 }, arm: { col: 'b', hand: 'b', len: .26, r: .13 }, leg: { col: 'a', len: .06, r: .12, gap: .3, foot: 'a' }, neck: .9,
      face: { eye: 'oval', eyeS: 1.05, mouth: 'smile', mouthS: 1.2, eyeX: 20, eyeY: -6, mouthY: -24 } },
    pre: function (b, f) {
      var hy = f.head.position.y - f.body.position.y, k = .62;
      f.headMesh.visible = false;
      var sheet = b.add(f.body, revolve(b, function (t, a) {
        if (t > k) { var u = (t - k) / (1 - k) * PI / 2; return [Math.cos(u), hy + Math.sin(u)]; }
        var v = t / k, w = Math.pow(1 - v, 6);
        return [.9 + .1 * v * v + .15 * Math.pow(1 - v, 4) + .03 * Math.cos(7 * a) * w, -.02 + v * hy + .07 * Math.cos(7 * a) * w];
      }, 64, 70), 'b', null, [1, 1, .95]);
      f.faceOn = [sheet];
    },
    extra: function (b, f) {
      f.arms.forEach(function (g, i) { g.position.set((i ? 1 : -1) * .86, .62, .05); });
      taperTube(b, f.body, 'b', null, [[-.55, .12, -.7], [-.9, .08, -.82], [-1.18, .2, -.74], [-1.28, .4, -.56]], .16, .04);
    } },

  { id: 'cloud', name: 'Cloud', note: 'A puffy cloud head in a raincoat and boots.', colors: [0xEDBA2E, 0x4DB4FF],
    cfg: { head: { col: 0x9DB3D6, r: [1.02, .86, .9] }, body: { col: 'a', wb: .7, wt: .44 }, arm: { col: 'a', hand: 0x9DB3D6 }, leg: { col: 0x9DB3D6, foot: 'b' }, pose: { armL: 1.5 },
      face: { eye: 'dot', eyeS: 1.1, mouth: 'smile', mouthS: 1.2, eyeX: 21, eyeY: -8, mouthY: -27 } },
    extra: function (b, f) {
      var puff = function (yaw, el, r, d) {
        var y = yaw * PI / 180, e = el * PI / 180;
        b.add(f.head, b.sph(), 0x9DB3D6, [Math.sin(y) * Math.cos(e) * d * 1.02, Math.sin(e) * d * .86, Math.cos(y) * Math.cos(e) * d * .9], r);
      };
      puff(0, 72, .58, .7);
      [-1, 1].forEach(function (s) { puff(s * 60, 38, .52, .78); puff(s * 96, 2, .42, .82); puff(s * 140, 28, .5, .66); });
      puff(180, 40, .52, .62); puff(180, 0, .46, .62);
      b.add(f.body, b.sph(), 'a', [0, .86, 0], [.5, .12, .44]);
      b.add(f.body, b.sph(), 'k', [0, .6, .43], .035); b.add(f.body, b.sph(), 'k', [0, .4, .5], .035);
    } },

  { id: 'owl', name: 'Owl', note: 'Big ringed eyes, ear tufts and wing arms. Wise but small.', colors: [0x8E6FD8, 0xF6C445],
    cfg: { head: { r: [1.06, .94, .95] }, body: { wb: .72, wt: .5, h: .92 }, arm: { wing: true, len: .5, r: .16, col: 0x6A4FB0 }, leg: { col: 'b', r: .12, len: .2, foot: 'b' },
      face: { eye: 'dot', eyeS: 1.15, eyeX: 28, eyeY: 2, mouth: 'none', blush: false } },
    pre: function (b, f) {
      [-1, 1].forEach(function (s) { decal(b, f.head, [f.headMesh], 'c', [0, 0, 0], s * 28, 2, 23, 25, .006); });
    },
    extra: function (b, f) {
      ears(b, f, function (s) { b.add(f.head, b.cone(.2, .38), 'a', [s * .6, .66, .05], [1, 1, .45], [0, 0, -s * .5]); });
      b.add(f.head, b.cone(.12, .26), 'b', [0, -.16, .9], [1, .8, 1], [PI / 2 + .5, 0, 0]);
      belly(b, f, 'c', .36, 28, 26);
    } },

  { id: 'penguin', name: 'Penguin', note: 'A teal coat, a heart-shaped white face and flipper arms.', colors: [0x3E8A92, 0xFF9A3D],
    cfg: { head: { r: [1, .93, .95] }, body: { wb: .74, wt: .5, h: .92 }, arm: { wing: true, len: .42, r: .13 }, leg: { col: 'b', r: .12, len: .2, foot: 'b' }, face: { eye: 'dot', eyeX: 20, eyeY: 0, mouth: 'none' } },
    pre: function (b, f) {
      [-1, 1].forEach(function (s, i) { decal(b, f.head, [f.headMesh], 'w', [0, 0, 0], s * 17, -6, 25, 36, .006 + i * .002); });
    },
    extra: function (b, f) {
      b.add(f.head, b.cone(.13, .22), 'b', [0, -.2, .93], [1.2, .7, 1], [PI / 2, 0, 0]);
      belly(b, f, 'w', .38, 38, 34);
      b.add(f.body, b.cone(.16, .32), 'a', [0, .16, -f.bodyR(.1) * f.bodyD - .02], [1, 1, .6], [-PI / 2 - .4, 0, 0]);
    } },

  { id: 'bee', name: 'Bee', note: 'A round bee with clean stripes, curled feelers and two clear wings a side that buzz. Comes in seven kinds, with an optional accessory.', colors: [0xFFCB3D, 0x2B3040],
    cfg: BEE.cfg, variants: BEE.variants, accessories: BEE.accessories,
    pre: function (b, f) { if (f.opt.face) f.faceOn = [decal(b, f.head, [f.headMesh], f.opt.face, [0, 0, 0], 0, -10, 46, 36, .006)]; },
    extra: function (b, f) { BEE.build(b, f, f.opt); } },

  { id: 'alien', name: 'Alien', note: 'A wide head, glowing feelers and big shining eyes.', colors: [0x9B7BFF, 0x5FF2C8],
    cfg: { head: { r: [1.2, .86, .95] }, body: { wb: .56, wt: .42, h: .9 }, arm: { hand: 'b' }, face: { eye: 'sparkle', eyeS: 1.08, eyeX: 26, eyeY: -4, mouth: 'tiny', mouthY: -26, blushCol: 0xFF8FC8 } },
    extra: function (b, f) {
      ears(b, f, function (s) { b.add(f.head, b.cap(.055, .42), 'a', [s * .5, .98, 0], null, [0, 0, -s * .45]); b.add(f.head, b.sph(), 'I', [s * .62, 1.24, 0], .14); });
      b.add(f.body, b.sph(), 'b', [0, .5, f.bodyR(.5) * f.bodyD * .8], [.12, .12, .06]);
    } }
];
DESIGNS.forEach(function (d) { if (!d.mood) d.mood = 'cute'; });
function designById(id) { for (var i = 0; i < DESIGNS.length; i++) if (DESIGNS[i].id === id) return DESIGNS[i]; return DESIGNS[0]; }
/* A design may list presets: variants [{ id, name, note, colors, cfg, opt }] (opt goes to the design's
   extra as f.opt) and accessories [{ id, name }] (f.accessory). The first variant is the default. */
function variantOf(d, id) { var v = d.variants; if (!v || !v.length) return null; for (var i = 0; i < v.length; i++) if (v[i].id === id) return v[i]; return v[0]; }

/* ---------- tiles ---------- */
function lightsFor(style, scene) {
  var key = new T.DirectionalLight(0xffffff, 2.4); key.position.set(-4, 7, 7);
  var back = new T.DirectionalLight(0xffffff, 1.3); back.position.set(5, 4, -6);
  var hemi = new T.HemisphereLight(0xffffff, 0x8a93a8, 1.5);
  if (style === 'toon') { key.intensity = 3.0; hemi.intensity = 1.7; back.intensity = 0; }
  if (style === 'clay' || style === 'plush') { key.intensity = 2.0; hemi.intensity = 1.7; }
  if (style === 'jelly') { key.intensity = 1.2; hemi.intensity = .9; }
  if (style === 'porcelain') { key.intensity = 1.5; hemi.intensity = 1.0; back.intensity = .6; }
  var L = (STYLE_FX[style] || {}).lights;
  if (L) {
    if (L.key != null) key.intensity = L.key;
    if (L.back != null) back.intensity = L.back;
    if (L.hemi != null) hemi.intensity = L.hemi;
    if (L.keyCol) key.color.set(L.keyCol);
    if (L.backCol) back.color.set(L.backCol);
    if (L.ground) hemi.groundColor.set(L.ground);
    if (L.keyPos) key.position.set(L.keyPos[0], L.keyPos[1], L.keyPos[2]);
  }
  scene.add(key, back, hemi);
}

function Tile(canvas, opts) {
  this.canvas = canvas; this.opts = opts; this.ctx = canvas.getContext('2d');
  this.visible = true; this.phase = opts.phase || 0;
  this.resize();
  this.rebuild();
}
/* Free the old figure's geometry and materials. Textures are shared between tiles and kept. */
Tile.prototype.dispose = function () {
  if (!this.scene) return;
  var gs = [], ms = [];
  this.scene.traverse(function (n) {
    if (n.geometry && gs.indexOf(n.geometry) < 0) gs.push(n.geometry);
    if (n.material) [].concat(n.material).forEach(function (m) { if (ms.indexOf(m) < 0) ms.push(m); });
  });
  gs.forEach(function (g) { g.dispose(); });
  ms.forEach(function (m) { m.dispose(); });
  for (var k in decoCache) if (gs.indexOf(decoCache[k]) >= 0) delete decoCache[k];
  this.scene = null;
};
Tile.prototype.rebuild = function () {
  var o = this.opts, d = designById(o.design), v = variantOf(d, o.variant);
  this.dispose(); this.dirty = true;
  var scene = new T.Scene();
  var fig = buildFigure(d, o.style || 'soft', o.colors || (v && v.colors) || d.colors, o.over, v, o.accessory);
  scene.add(fig.root); scene.add(fig.shadow);
  lightsFor(o.style || 'soft', scene);
  this.fx = fig.b.fx;
  if (this.fx.disc) {
    /* the hologram's projector disc */
    var disc = new T.Mesh(new T.CircleGeometry(1.1, 48), additive(new T.MeshBasicMaterial({ color: 0x5FE8FF, opacity: .35 })));
    disc.rotation.x = -PI / 2; disc.position.y = .01; scene.add(disc);
  }
  this.scene = scene; this.fig = fig;
  this.box = new T.Box3().setFromObject(o.focus === 'head' ? fig.head : fig.root);
  if (o.focus !== 'head') this.box.min.y = 0;
  this.aim();
};
/* The camera looks at the figure's centre. pitch (radians, up is positive; default a slight look
   down) and zoom (default 1, larger is closer) orbit it round that centre; yaw turns the figure. */
Tile.prototype.aim = function () {
  var o = this.opts, size = this.box.getSize(new T.Vector3()), c = this.box.getCenter(new T.Vector3());
  var w = this.canvas.width, h = this.canvas.height, fov = 24;
  var cam = new T.PerspectiveCamera(fov, w / h, .1, 100);
  var need = Math.max(size.y * (o.focus === 'head' ? 1.12 : 1.16), Math.max(size.x, size.z) * 1.25 / (w / h));
  if (o.frame) need = o.frame;
  var dist = need / 2 / Math.tan(fov * PI / 360);
  var cy = o.frame ? o.frame / 2 - .12 : c.y;
  if (o.pitch == null && o.zoom == null) cam.position.set(0, cy + dist * .12, dist);
  else {
    var p = o.pitch == null ? Math.atan(.12) : o.pitch, R = dist * Math.sqrt(1.0144) / (o.zoom || 1);
    cam.position.set(0, cy + R * Math.sin(p), R * Math.cos(p));
  }
  cam.lookAt(0, cy, 0);
  /* near and far hug the figure (within about 3.2 of the centre), so thin layers such as wing
     patterns keep enough depth precision not to flicker through each other */
  var cd = cam.position.distanceTo(new T.Vector3(0, cy, 0));
  cam.near = Math.max(.1, cd - 3.2); cam.far = cd + 6; cam.updateProjectionMatrix();
  this.cam = cam; this.dirty = true;
};
/* Change options on this tile. Design, variant, accessory, style, colours, focus, frame and over rebuild the figure;
   the rest only redraw it. */
Tile.prototype.set = function (changes) {
  var o = this.opts, re = false, k;
  for (k in changes) {
    if (o[k] === changes[k]) continue;
    o[k] = changes[k];
    if (/^(design|variant|accessory|style|colors|focus|frame|over)$/.test(k)) re = true;
  }
  if (re) this.rebuild(); else this.aim();
  kick();
};
/* Size the canvas to its box on screen: device pixels up to a ratio of 2, and with opts.maxPx a
   cap on the longest side (CSS scales the rest). Call again when the box changes size. */
Tile.prototype.resize = function () {
  var c = this.canvas, o = this.opts, dpr = Math.min(window.devicePixelRatio || 1, 2);
  getRenderer();
  var w = c.clientWidth || c.width, h = c.clientHeight || c.height;
  if (o.maxPx) dpr = Math.min(dpr, o.maxPx / Math.max(w, h));
  var W = Math.max(1, Math.round(w * dpr)), H = Math.max(1, Math.round(h * dpr));
  if (W === c.width && H === c.height && this.cam) return;
  c.width = W; c.height = H;
  if (W > maxW || H > maxH) {
    maxW = Math.max(maxW, W); maxH = Math.max(maxH, H);
    getRenderer().setSize(maxW, maxH, false);
  }
  if (this.box) this.aim();
  kick();
};
Tile.prototype.draw = function (t) {
  var o = this.opts, f = this.fig, r = getRenderer(), w = this.canvas.width, h = this.canvas.height;
  var still = o.still, px = this.canvas.clientWidth ? w / this.canvas.clientWidth : 1;
  this.dirty = false;
  /* fxScale: how much larger the flat effects are drawn, in CSS pixels (1 on the boards) */
  FXU.value = o.fxScale ? o.fxScale * px : 1;
  var tt = still ? 0 : t + this.phase;
  f.root.rotation.y = (o.yaw == null ? -.3 : o.yaw) + (still ? 0 : Math.sin(tt * .55) * .38);
  f.root.position.y = (f.cfg.float || 0) + (still ? 0 : Math.abs(Math.sin(tt * 1.6)) * .03);
  f.arms[1].rotation.z = f.arms[1].userData.base + (still ? 0 : Math.sin(tt * 6) * .22);
  var blink = !still && (tt % 3.4) < .12 ? .12 : 1;
  f.eyes.forEach(function (e) { e.scale.y = blink; });
  /* a design's own idle motion (wings, feelers, gills); it sets the rest pose when still */
  if (f.tick) f.tick(tt, still);
  r.setViewport(0, 0, w, h); r.setScissor(0, 0, w, h);
  r.clear();
  r.render(this.scene, this.cam);
  this.ctx.clearRect(0, 0, w, h);
  this.ctx.drawImage(r.domElement, 0, maxH - h, w, h, 0, 0, w, h);
  if (this.fx.post) this.fx.post(this.ctx, w, h, tt, o.fxScale ? o.fxScale * px : px);
};

/* One frame loop for every tile. It keeps running while any tile moves; a still tile is drawn
   again only when something about it changed. kick() asks for a frame. */
var pending = false;
function kick() { if (!pending) { pending = true; requestAnimationFrame(loop); } }
function loop(ms) {
  var t = ms / 1000, moving = false;
  pending = false;
  for (var i = 0; i < tiles.length; i++) {
    var tl = tiles[i];
    if (!tl.opts.still) moving = true;
    if (tl.visible && (tl.dirty || (!tl.opts.still && !reduced))) tl.draw(t);
  }
  if (moving && !reduced) kick();
}
var reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
var io = window.IntersectionObserver ? new IntersectionObserver(function (es) {
  es.forEach(function (e) { if (e.target._tile) e.target._tile.visible = e.isIntersecting; });
  kick();
}, { rootMargin: '200px' }) : null;

/* opts besides the design: yaw, pitch, zoom (camera round the figure), still, fxScale, maxPx */
function mount(canvas, opts) {
  var tile = new Tile(canvas, opts || {});
  canvas._tile = tile; tiles.push(tile);
  if (io) io.observe(canvas);
  tile.draw(0);
  kick();
  return tile;
}
function setAll(key, value) {
  tiles.forEach(function (t) { if (!t.opts.lock) { t.opts[key] = value; t.rebuild(); } });
  kick();
}

/* util is for files that add designs to Chibi.designs from outside this file */
window.Chibi = { mount: mount, setAll: setAll, styles: STYLES, designs: DESIGNS, tiles: tiles, util: { lathe: lathe, superSphere: superSphere, ears: ears, tail: tail, taperTube: taperTube, mix: mix, revolve: revolve, decal: decal, scarf: scarf, belly: belly, plate: plate, front: front, PI: PI,
  variantOf: variantOf, outline: outline, flat: flat, tube: tube, bendGeo: bendGeo, seeThrough: seeThrough, bee: BEE } };
})();
