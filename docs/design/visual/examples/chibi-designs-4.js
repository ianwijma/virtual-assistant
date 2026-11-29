/*
  More character designs for the character boards: odd, funny and cute ones.
  Load after chibi-kit.js. Each entry has the same shape as the kit's own
  designs, plus a mood. The part helpers are listed in the comment above them
  in chibi-kit.js. Nothing here is decided.
*/
(function () {
'use strict';
var T = THREE, PI = Math.PI, U = Chibi.util, front = U.front, decal = U.decal, tail = U.tail;
U.over = function (a, b) { for (var k in b || {}) a[k] = b[k]; return a; };
function mirror(fn) { [-1, 1].forEach(fn); }
function ring(b, parent, k, n, y, rad, size, scl) {
  for (var i = 0; i < n; i++) { var a = i / n * PI * 2; b.add(parent, b.sph(), k, [Math.sin(a) * rad, y, Math.cos(a) * rad], scl || size); }
}

/* The butterfly (also Chibi.util.butterfly), with wing-pattern presets in BF.variants.
   Each wing is a thin shaped sheet with its pattern laid on both faces. The two wings of a side
   hang from one hinge at the back (f.parts.wings), and the upper and lower wing each have their
   own pivot (f.parts.upper, f.parts.lower), so they can open, close and flutter. */
var BF = {
  colors: [0xB7A2FF, 0x4CC4E6],
  cfg: { head: { r: [1, .93, .95] }, body: { wb: .58, wt: .44, h: .88 }, arm: { r: .1, hand: 'a' }, leg: { r: .1, len: .24, foot: 'b' },
    face: { eye: 'oval', eyeS: 1.08, eyeX: 23, eyeY: -3, mouth: 'tiny', mouthS: 1.25, mouthY: -23, blush: true } },
  upper: [[0, 0], [.12, .4], [.42, .92], [.88, 1.34], [1.34, 1.56], [1.68, 1.5], [1.84, 1.2], [1.76, .8], [1.52, .42], [1.12, .16], [.55, .02]],
  lower: [[0, 0], [.5, -.04], [1.0, -.2], [1.24, -.5], [1.16, -.86], [.86, -1.06], [.46, -1.02], [.16, -.72], [.02, -.34]],
  /* colours from the figure's pair: a near the body, b toward the edge, a dark rim, light dots */
  palette: function (b, over) {
    var A = b.colors[0], B = b.colors[1];
    var C = { a: A, b: B, mid: U.mix(A, B, .55).getHex(), dark: U.mix(B, 0x15122A, .66).getHex(), vein: U.mix(B, 0x15122A, .45).getHex(),
      light: U.mix(A, 0xffffff, .82).getHex(), pale: U.mix(A, 0xffffff, .55).getHex() };
    for (var k in over || {}) C[k] = over[k];
    return C;
  },
  /* one wing, pts already mirrored; w: { layers: [[scale, colour]], origin, dots: [minDist, every, scale],
     spots: [[x, y, r]], veins: [[x, y]] (ends, from the root), glass } */
  wing: function (b, parent, pts, w, C) {
    var org = w.origin || [0, 0], bend = function (x, y) { return -.05 * x * x - .03 * y * y; };
    var zs = .036, dz = .0045, i, n = 0;
    var both = function (k, P, o) { [1, -1].forEach(function (side) { var q = {}; for (var key in o) q[key] = o[key]; q.z = side * (zs + dz * n); q.bend = bend; U.flat(b, parent, k, P, q); }); n++; };
    if (w.glass) {
      /* clear panes in a coloured frame */
      U.flat(b, parent, C.b, pts, { depth: .03, bend: bend, hole: w.glass, origin: org, line: false });
      U.flat(b, parent, C.pale, pts, { opacity: w.paneOp || .62, bend: bend, scale: w.glass * 1.02, origin: org });
      both(C.dark, pts, { hole: .965, origin: org });
      both(C.mid, pts, { scale: w.glass + .02, hole: w.glass, origin: org });
      for (i = 1; i < (w.layers || []).length; i++) both(w.layers[i][1], pts, { scale: w.layers[i][0], origin: w.layers[i][2] || org });
    } else {
      U.flat(b, parent, w.layers[0][1], pts, { depth: .03, bend: bend, line: false });
      for (i = 1; i < w.layers.length; i++) both(w.layers[i][1], pts, { scale: w.layers[i][0], origin: w.layers[i][2] || org });
    }
    (w.veins || []).forEach(function (v) {
      var dx = v[0] - org[0], dy = v[1] - org[1], L = Math.sqrt(dx * dx + dy * dy), nx = -dy / L * (w.veinW || .02), ny = dx / L * (w.veinW || .02);
      var at = function (t, k) { return [org[0] + dx * t + nx * k, org[1] + dy * t + ny * k]; };
      both(w.veinCol || C.vein, [at(.18, 0), at(.4, .8), at(.65, 1), at(.88, .6), at(1, 0), at(.88, -.6), at(.65, -1), at(.4, -.8)], { sharp: true });
    });
    (w.spots || []).forEach(function (sp) {
      var disc = function (r) { var q = []; for (var j = 0; j < 8; j++) { var a = j / 8 * PI * 2; q.push([sp[0] + Math.cos(a) * r, sp[1] + Math.sin(a) * r]); } return q; };
      both(sp[3] || C.light, disc(sp[2]), {});
      both(sp[4] || C.vein, disc(sp[2] * .5), {});
      if (sp[5]) both(C.pale, disc(sp[2] * .18), {});
    });
    if (w.dots) {
      var P = U.outline(pts, 72), d = w.dots;
      for (i = 0; i < P.length; i++) {
        var p = P[i], ex = p.x - org[0], ey = p.y - org[1];
        if (Math.sqrt(ex * ex + ey * ey) < d[0] || i % d[1]) continue;
        var cx = org[0] + ex * d[2], cy = org[1] + ey * d[2], r = d[3] || .045, q = [];
        for (var j = 0; j < 8; j++) { var a = j / 8 * PI * 2; q.push([cx + Math.cos(a) * r, cy + Math.sin(a) * r]); }
        both(C.light, q, {});
        n--;
      }
      n++;
    }
  },
  pattern: function (C) {
    return {
      upper: { layers: [[1, C.dark], [.87, C.b], [.68, C.mid], [.44, C.a]], origin: [.1, .05], dots: [1.25, 5, .935],
        spots: [[1.2, 1.02, .2]], veins: [[1.62, 1.3], [1.66, .82], [1.25, .3]] },
      lower: { layers: [[1, C.dark], [.84, C.b], [.62, C.mid], [.38, C.a]], origin: [.08, -.04], dots: [.8, 6, .9],
        spots: [[.74, -.6, .14]], veins: [[1.0, -.4], [.6, -.9]] }
    };
  },
  build: function (b, f, o) {
    var h = f.bodyH, rB = f.bodyR, D = f.bodyD, B = f.body, H = f.head, C = BF.palette(b, o.palette), pat = (o.pattern || BF.pattern)(C);
    f.parts = { wings: [], upper: [], lower: [], feelers: [] };
    mirror(function (s) {
      var mir = function (pts) { return pts.map(function (p) { return [s * p[0], p[1]]; }); };
      var mirW = function (w) {
        var q = {}; for (var k in w) q[k] = w[k];
        if (w.origin) q.origin = [s * w.origin[0], w.origin[1]];
        if (w.layers) q.layers = w.layers.map(function (l) { return l[2] ? [l[0], l[1], [s * l[2][0], l[2][1]]] : l; });
        if (w.spots) q.spots = w.spots.map(function (p) { var r = p.slice(); r[0] *= s; return r; });
        if (w.veins) q.veins = w.veins.map(function (p) { return [s * p[0], p[1]]; });
        return q;
      };
      var ty = o.wingT || .8, hg = new T.Group();
      hg.position.set(s * .08, ty * h, -rB(ty) * D - .12); hg.userData.s = s; B.add(hg); f.parts.wings.push(hg);
      var sc = o.scale || 1;
      var ug = new T.Group(); ug.position.z = -.07; ug.rotation.set(-.58, 0, s * .1); ug.scale.setScalar(sc * 1.12); hg.add(ug); f.parts.upper.push(ug);
      var lg = new T.Group(); lg.position.z = .07; lg.rotation.set(.28, 0, s * (o.lowerTilt || .32)); lg.scale.setScalar(sc * (o.lowerScale || .95)); hg.add(lg); f.parts.lower.push(lg);
      BF.wing(b, ug, mir(o.upper || BF.upper), mirW(pat.upper), C);
      BF.wing(b, lg, mir(o.lower || BF.lower), mirW(pat.lower), C);
      b.add(hg, b.sph(), 'a', [0, 0, .08], [.1, .12, .18]);
      /* feeler: slender, with a small curl and a round tip */
      var fg = new T.Group(); fg.position.set(s * .26, .82, .18); H.add(fg); f.parts.feelers.push(fg);
      var fp = o.feeler || [[0, 0, 0], [s * .04, .34, .05], [s * .14, .66, .08], [s * .3, .86, .08], [s * .46, .86, .07], [s * .5, .74, .06]];
      U.tube(b, fg, C.dark, fp, .028, false);
      b.add(fg, b.sph(), C.dark, fp[fp.length - 1], .07);
    });
    /* a soft collar where the head meets the body */
    b.add(B, b.torus(rB(.84) * .98, .09), C.pale, [0, .84 * h, 0], [1, 1, D * 1.05], [PI / 2, 0, 0]);
    var open = o.open == null ? .3 : o.open;
    f.tick = function (t, still) {
      var w = still ? 0 : .09 * Math.sin(t * 1.25), w2 = still ? 0 : .09 * Math.sin(t * 1.25 - .5);
      f.parts.wings.forEach(function (g) { g.rotation.y = g.userData.s * (open + w); });
      f.parts.lower.forEach(function (g) { g.rotation.y = g.parent.userData.s * (w2 - w) * .5; });
      f.parts.feelers.forEach(function (g, i) { g.rotation.z = still ? 0 : .05 * Math.sin(t * 1.5 + i * 2); });
    };
  }
};
U.butterfly = BF;
/* wing outlines and the wing-pattern presets, after real butterflies */
var K = 0x1C1820, OUT = {
  tailed: { upper: [[0, 0], [.1, .42], [.4, .95], [.9, 1.42], [1.45, 1.72], [1.92, 1.8], [1.9, 1.46], [1.64, .9], [1.3, .45], [.95, .16], [.5, .02]],
    lower: [[0, 0], [.5, -.05], [.95, -.22], [1.12, -.5], [1.02, -.8], [.9, -.94], [.92, -1.3], [.84, -1.52], [.7, -1.38], [.64, -1.04], [.4, -.98], [.14, -.7], [.02, -.34]], lowerScale: .88, lowerTilt: .5 },
  round: { upper: [[0, 0], [.15, .5], [.5, 1.05], [1.0, 1.42], [1.5, 1.52], [1.82, 1.32], [1.88, .92], [1.68, .5], [1.26, .18], [.6, .02]],
    lower: [[0, 0], [.55, -.06], [1.0, -.28], [1.15, -.62], [.98, -.95], [.6, -1.05], [.25, -.82], [.04, -.4]] }
};
function bfv(id, name, note, colors, outline, palette, pattern) {
  var opt = { palette: palette, pattern: pattern };
  if (outline) for (var k in OUT[outline]) opt[k] = OUT[outline][k];
  return { id: id, name: name, note: note, colors: colors, opt: opt };
}
var UO = [.1, .05], LO = [.08, -.04];
BF.variants = [
  { id: 'own', name: 'Own colours', note: 'The pattern takes the assistant’s two colours: its own near the body, the second toward a dark rim with light dots.', opt: {} },
  bfv('monarch', 'Monarch', 'Orange with heavy black veins, a black rim and two rows of white dots.', [0xFFB874, 0xF07A1A], null,
    { dark: K, pale: 0xFFE6C8, light: 0xFFFFFF },
    function () { return {
      upper: { layers: [[1, K], [.89, 0xF07A1A], [.58, 0xF79A30], [.36, K, [1.84, 1.4]]], origin: UO, dots: [1.1, 4, .945, .035],
        veinCol: K, veinW: .028, veins: [[1.62, 1.36], [1.76, .98], [1.56, .52], [1.12, .2], [1.15, 1.32]] },
      lower: { layers: [[1, K], [.86, 0xF07A1A], [.52, 0xF79A30]], origin: LO, dots: [.7, 4, .93, .035],
        veinCol: K, veinW: .026, veins: [[1.12, -.45], [.98, -.86], [.56, -.98], [.24, -.72]] } }; }),
  bfv('morpho', 'Blue Morpho', 'Large round wings of bright electric blue with a black edge and a few white spots.', [0xA6CBFF, 0x2F8BFF], 'round',
    { dark: 0x0E1626, pale: 0xDCEBFF, light: 0xFFFFFF },
    function () { return {
      upper: { layers: [[1, 0x0E1626], [.84, 0x2A7EF2], [.58, 0x4FB6FF], [.3, 0x3A8CF5]], origin: UO, dots: [1.3, 7, .93, .03], veinCol: 0x1E5FC8, veinW: .012, veins: [[1.6, 1.3], [1.7, .85], [1.3, .35]] },
      lower: { layers: [[1, 0x0E1626], [.82, 0x2A7EF2], [.55, 0x4FB6FF]], origin: LO, dots: [.8, 8, .9, .03], veinCol: 0x1E5FC8, veinW: .012, veins: [[1.0, -.5], [.6, -.92]] } }; }),
  bfv('swallowtail', 'Swallowtail', 'Yellow and black with long tails, a blue band and a red spot by each tail.', [0xFFE484, 0xFFD43B], 'tailed',
    { dark: K, pale: 0xFFF3C2, light: 0xFFE27A },
    function () { return {
      upper: { layers: [[1, K], [.9, 0xFFD84A], [.82, K], [.73, 0xFFD84A], [.3, K, [.42, .9]]], origin: UO, veinCol: K, veinW: .03, veins: [[1.7, 1.5], [1.6, .9], [1.2, .35], [1.25, 1.4]] },
      lower: { layers: [[1, K], [.88, 0x4C86FF], [.8, K], [.68, 0xFFD84A]], origin: LO, spots: [[.8, -.9, .12, 0xFF5A2E, K]], veinCol: K, veinW: .026, veins: [[.95, -.45], [.7, -1.0]] } }; }),
  bfv('peacock', 'Peacock', 'Rust red with four big eye spots of yellow, blue and black.', [0xF5A592, 0xC8382E], null,
    { dark: 0x3B2420, pale: 0xFFE3D8, light: 0xFFF2E0 },
    function () { return {
      upper: { layers: [[1, 0x3B2420], [.9, 0xC63A2E], [.5, 0xAE3028]], origin: UO, spots: [[1.3, 1.12, .34, 0xFFDC7A, 0x2E4FA8, true]], veinCol: 0x7A2A22, veinW: .012, veins: [[1.2, .3]] },
      lower: { layers: [[1, 0x2A1C1A], [.88, 0x4E2622], [.6, 0x7A3028]], origin: LO, spots: [[.74, -.6, .27, 0xD8E2F0, 0x161620, true]] } }; }),
  bfv('glasswing', 'Glasswing', 'Clear glass panes in a dark brown frame with fine veins and a ring of white dots.', [0xE6D2C6, 0x3A2420], 'round',
    { b: 0x3A2420, dark: 0x1E1414, mid: 0x6A4636, pale: 0xFFFFFF, light: 0xFFFFFF, vein: 0x3A2420 },
    function () { return {
      upper: { glass: .78, paneOp: .3, layers: [[0, 0], [.2, 0xFFFFFF, [1.8, 1.25]]], origin: UO, dots: [1.2, 5, .89, .035], veinW: .012, veins: [[1.6, 1.3], [1.7, .85], [1.3, .35]] },
      lower: { glass: .74, paneOp: .3, origin: LO, dots: [.8, 6, .87, .035], veinW: .012, veins: [[1.0, -.5], [.6, -.92]] } }; }),
  bfv('emerald', 'Emerald swallowtail', 'Velvet black with a glowing green band, blue on the lower wings and tails.', [0xA2EACA, 0x2FD39A], 'tailed',
    { dark: 0x10181A, pale: 0xD8F8EA, light: 0x8FF0C8 },
    function () { return {
      upper: { layers: [[1, 0x10181A], [.8, 0x152426], [.7, 0x2FD8A0], [.5, 0x18292C]], origin: UO },
      lower: { layers: [[1, 0x10181A], [.82, 0x18292C], [.7, 0x2A9BE8], [.5, 0x18292C]], origin: LO, spots: [[.8, -.92, .1, 0xFF6A8A, 0x10181A]] } }; }),
  bfv('emperor', 'Purple Emperor', 'Dark purple with a white band across both wings and an orange-ringed eye.', [0xC6AEEE, 0x6B3FB8], null,
    { dark: 0x231A2A, pale: 0xEDE4FA, light: 0xFFFFFF },
    function () { return {
      upper: { layers: [[1, 0x231A2A], [.92, 0x6B3FB8], [.68, 0xF4F0F6], [.57, 0x3A2A52], [.32, 0x6B3FB8]], origin: UO },
      lower: { layers: [[1, 0x231A2A], [.9, 0x5A3A9A], [.62, 0xF4F0F6], [.5, 0x3A2A52]], origin: LO, spots: [[.84, -.62, .13, 0xF09030, 0x1A1420]] } }; }),
  bfv('sunset', 'Sunset', 'Rainbow bands of green, orange and blue on black, with tails (after the sunset moth).', [0xFFBC94, 0xFF6A3D], 'tailed',
    { dark: 0x15121C, pale: 0xFFE6D6, light: 0xFFFFFF },
    function () { return {
      upper: { layers: [[1, 0x15121C], [.9, 0x2BD6A0], [.82, 0x15121C], [.72, 0xFF8A3D], [.62, 0x15121C], [.52, 0x3BC0FF], [.4, 0x15121C]], origin: UO },
      lower: { layers: [[1, 0x15121C], [.88, 0xFF5A4A], [.78, 0xFFB03D], [.68, 0x2BD6A0], [.56, 0x15121C]], origin: LO } }; }),
  bfv('orangetip', 'Orange-tip', 'Clean white wings with bright orange tips, a small black dot and soft green-mottled lower wings.', [0xFFEAD0, 0xFF8A2A], null,
    { dark: 0x5A5F6A, pale: 0xFFFFFF, light: 0xFFFFFF },
    function () { return {
      upper: { layers: [[1, 0x9AA0A8], [.97, 0xFFFFFF], [.46, 0xFF8A2A, [1.84, 1.36]], [.16, 0x4A4F5A, [1.84, 1.36]], [.1, 0x2A2A30, [1.12, 1.0]]], origin: UO },
      lower: { layers: [[1, 0xBCCCAA], [.96, 0xF4F6EE], [.82, 0xD2E2C0], [.6, 0xEEF3E6], [.38, 0xCADBB8]], origin: LO } }; })
];

/* The axolotl (also Chibi.util.axolotl), with colour presets in AX.variants. Each gill stalk has its own pivot
   where it leaves the head (f.parts.gills), and the tail hangs from one pivot (f.parts.tail). */
var AX = {
  colors: [0xF7B6C8, 0xE8577E],
  cfg: { head: { r: [1.22, .84, .95] }, body: { wb: .64, wt: .48, h: .86 }, arm: { hand: 'a', r: .11 }, leg: { foot: 'a', len: .22 },
    face: { eye: 'dot', eyeS: 1.14, eyeX: 38, eyeY: 2, mouth: 'wide', mouthS: .95, mouthY: -14, blush: true } },
  /* the gill stalks: [height on the head, angle up from level (deg), length] */
  stalks: [[.36, 40, .56], [.1, 10, .62], [-.16, -20, .5]],
  /* one gill along +x (or -x for s = -1) in the group's plane */
  gill: function (b, g, s, L, kind, C, i) {
    var j, t;
    if (kind === 'paddle') {
      /* a soft leaf with a scalloped edge on a short stalk */
      var P = [];
      for (j = 0; j < 28; j++) { var a = j / 28 * PI * 2, sc = 1 + .1 * Math.cos(a * 9); P.push([s * (L * .55 + Math.cos(a) * L * .5 * sc), Math.sin(a) * L * .26 * sc]); }
      U.flat(b, g, C.gill, P, { depth: .03 });
      U.tube(b, g, C.rib, [[0, 0, .02], [s * L * .55, .01, .025], [s * L * .9, 0, .02]], .025, false);
      return;
    }
    var curve = kind === 'ribbon' ? [[0, 0, 0], [s * L * .45, .04, -.05], [s * L * .8, -.04, -.14], [s * L, -.14, -.2]] : [[0, 0, 0], [s * L * .5, .035, 0], [s * L, .02, 0]];
    U.tube(b, g, C.gill, curve, kind === 'ribbon' ? .04 : .048, false);
    var cv = new T.CatmullRomCurve3(curve.map(function (p) { return new T.Vector3(p[0], p[1], p[2]); }));
    var n = kind === 'ribbon' ? 8 : 5;
    for (j = 0; j < n; j++) {
      t = .3 + .62 * j / (n - 1);
      var p = cv.getPointAt(t), sz = (kind === 'ribbon' ? .7 : 1) * (.8 + .35 * Math.sin(PI * (t - .2)));
      [1, -1].forEach(function (u) {
        if (kind === 'ribbon' && u < 0) return;
        b.add(g, b.sph(), C.fringe, [p.x, p.y + u * .06 * sz, p.z], [.03 * sz, .085 * sz, .028], [0, 0, -u * s * .55]);
      });
    }
    b.add(g, b.sph(), C.fringe, cv.getPointAt(1).toArray(), kind === 'ribbon' ? .055 : .07);
  },
  build: function (b, f, o) {
    var h = f.bodyH, rB = f.bodyR, D = f.bodyD, B = f.body, Hd = f.head, R = f.cfg.head.r;
    var A = b.colors[0], Bc = b.colors[1];
    var C = U.over({ gill: Bc, rib: U.mix(Bc, 0x3A0A20, .3).getHex(), fringe: U.mix(Bc, A, .25).getHex(), fin: U.mix(A, Bc, .42).getHex(), finIn: U.mix(A, 0xffffff, .25).getHex(), belly: U.mix(A, 0xffffff, .35).getHex() }, o.palette);
    f.parts = { gills: [], tail: null };
    mirror(function (s) {
      (o.stalks || AX.stalks).forEach(function (q, i) {
        var y = q[0], z = -.22, x = R[0] * Math.sqrt(Math.max(.05, 1 - Math.pow(y / R[1], 2) - Math.pow(z / R[2], 2))) - .05;
        var g = new T.Group(); g.position.set(s * x, y, z);
        g.userData.base = [0, s * (o.gillBack == null ? .38 : o.gillBack), s * q[1] * PI / 180];
        g.rotation.set(g.userData.base[0], g.userData.base[1], g.userData.base[2]); Hd.add(g); f.parts.gills.push(g);
        AX.gill(b, g, s, q[2] * (o.gillLen || 1), o.gill || 'fern', C, i);
      });
    });
    /* tail: a soft tapered tube with a fin above and below, on one pivot at the back */
    var tl = o.tail || 1, ty = .18;
    var tg = new T.Group(); tg.position.set(0, ty * h, -rB(ty) * D * .7); B.add(tg); f.parts.tail = tg;
    U.taperTube(b, tg, 'a', null, [[0, 0, .1], [0, -.02, -.3 * tl], [0, .05, -.62 * tl], [0, .17, -.9 * tl]], .2, .05);
    var fin = new T.Group(); fin.rotation.y = PI / 2; tg.add(fin);
    var fh = o.finH || 1;
    var FP = [[.12, .14], [.42, .28 * fh], [.78, .42 * fh], [1.06 * tl, .4 * fh], [1.16 * tl, .2], [1.02 * tl, .02], [.72, -.13 * fh], [.38, -.17 * fh], [.12, -.12]];
    var FPs = FP.map(function (p) { return [p[0] * tl, p[1]]; });
    U.flat(b, fin, C.fin, FPs, { depth: .025 });
    [1, -1].forEach(function (side) { U.flat(b, fin, C.finIn, FPs, { scale: .62, origin: [.3, .05], z: side * .032 }); });
    if (o.ridge) {
      /* a low fin along the back, from the neck down to the tail */
      var rg = new T.Group(); rg.rotation.y = PI / 2; B.add(rg);
      var RP = [];
      for (var j = 0; j <= 8; j++) { var t = .25 + .55 * j / 8; RP.push([rB(t) * D * .92, t * h]); }
      for (j = 8; j >= 0; j--) { var t2 = .25 + .55 * j / 8; RP.push([rB(t2) * D * .92 + .18 * Math.sin(PI * j / 8), t2 * h]); }
      U.flat(b, rg, C.fin, RP, { depth: .02 });
    }
    U.belly(b, f, C.belly, .34, 30, 30);
    f.tick = function (t, still) {
      f.parts.gills.forEach(function (g, i) { var u = g.userData.base; g.rotation.set(u[0] + (still ? 0 : .08 * Math.sin(t * 1.3 + i * .9)), u[1], u[2] + (still ? 0 : .05 * Math.sin(t * 1.1 + i))); });
      tg.rotation.y = still ? 0 : .22 * Math.sin(t * 1.0);
    };
  }
};
U.axolotl = AX;
/* colour presets, after the colour kinds of the Minecraft axolotl and a few more */
function axv(id, name, note, colors, palette, cfg) { return { id: id, name: name, note: note, colors: colors, cfg: cfg, opt: { palette: palette } }; }
AX.variants = [
  axv('pink', 'Pink', 'Pale pink (leucistic) with deeper pink gills.', [0xF9C3D2, 0xE8577E]),
  axv('wild', 'Wild', 'Warm brown with darker olive-brown gills and a sandy belly.', [0x8C6B4F, 0x5F5A34], { fringe: 0x7A7240, belly: 0xB49678, fin: 0x9C7B5C, finIn: 0xAE8E70 }),
  axv('gold', 'Gold', 'Yellow-gold with orange gills.', [0xF6C944, 0xF07A2A], { belly: 0xFFE9A6, fin: 0xF6B43C }),
  axv('cyan', 'Cyan', 'Very pale, nearly white, with cyan gills fringed in pink.', [0xEEF4F7, 0x46CBE0], { fringe: 0xF6A0BE, fin: 0xD6EAF2, finIn: 0xF8FBFC, belly: 0xFFFFFF }),
  axv('blue', 'Blue', 'The rare one: deep blue with orange gills.', [0x3F5FD6, 0xFF9A3A], { fringe: 0xFFB45E, belly: 0x7E9AF0, fin: 0x5874E4, finIn: 0x7C94EE }),
  axv('lavender', 'Lavender', 'Soft lilac with violet gills.', [0xD3C0F5, 0x9A6AE6]),
  axv('mint', 'Mint', 'Pale mint with coral gills.', [0xC2F0DA, 0xFF8A7A], { fin: 0xA8E6CB, finIn: 0xDDF8EC }),
  axv('albino', 'Albino', 'White with red gills and rosy eyes.', [0xFFF5EF, 0xE33B55], { belly: 0xFFFFFF, fin: 0xFBDDE0 }, { face: { eyeCol: 0xC0344F } }),
  axv('melanoid', 'Melanoid', 'Soft charcoal all over, gills a shade lighter, pale eyes.', [0x35313E, 0x5A5068], { fringe: 0x6A5F7E, belly: 0x433E4D, fin: 0x413B4C, finIn: 0x4A4456 }, { face: { eyeCol: 0xEDE8F7, mouthCol: 0xEDE8F7 } })
];

Chibi.designs.push(
  { id: 'shard', name: 'Shard', mood: 'odd', note: 'A floating crystal with one eye and rings that circle it. Not quite a creature.', colors: [0x7C5CFF, 0x8EF0FF],
    cfg: { head: { shape: 'poly', poly: 'oct', r: [.9, 1.15, .9] }, body: { hide: true, h: .6 }, arm: { hide: true }, leg: { hide: true, len: .2 }, float: .55,
      face: { eye: 'none', mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head;
      var eye = b.eye('glow', 2.3, 1); b.place(h, [f.headMesh], eye, 0, 4, .01); f.eyes.push(eye.userData.lid);
      b.add(h, b.torus(1.45, .025), 'b', [0, 0, 0], null, [PI / 2 + .3, 0, .2]);
      b.add(h, b.torus(1.25, .02), 'b', [0, 0, 0], null, [PI / 2 - .5, 0, -.4]);
      [[1.3, .35, .5], [-1.2, -.3, .6], [.2, .4, -1.4]].forEach(function (p) { b.add(h, b.poly('tet'), 'b', p, .16); });
      b.add(h, b.poly('oct'), 'b', [0, -1.75, 0], [.35, .5, .35]);
    } },

  { id: 'watcher', name: 'Watcher', mood: 'odd', note: 'One huge eye held in a dark cloak. It only watches.', colors: [0x3A3550, 0xC2E04A],
    cfg: { head: { col: 'w', r: [1, 1, 1] }, body: { wb: .55, wt: .3, h: .8 }, arm: { hand: 'a', len: .32 }, leg: { len: .16, foot: 'a' }, neck: .75,
      face: { eye: 'none', mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head;
      var g = new T.Group();
      b.add(g, b.sph(), 'b', null, [.5, .5, .2]);
      b.add(g, b.sph(), 'D', [0, 0, .13], [.24, .24, .1]);
      b.add(g, b.sph(), 'H', [-.12, .14, .2], [.08, .08, .04]);
      b.place(h, [f.headMesh], g, 0, 0, -.12); f.eyes.push(g);
      [[55, 15, .4], [-60, 10, -.6], [70, -20, .3], [-65, -18, -.2]].forEach(function (v) {
        var v1 = new T.Group(); b.add(v1, b.sph(), 'n', null, [.18, .012, .012]); v1.children[0].rotation.z = v[2];
        b.place(h, [f.headMesh], v1, v[0], v[1], .005);
      });
      b.sheet(f.body, 'a', 'b', .55, .95, 1.0, 330, [0, .4, 0]);
      b.band(f, .06, .05, 'b');
    } },

  { id: 'butterfly', name: 'Butterfly', mood: 'cute', note: 'Big shaped wings that run from its own colour to its second, with a dark rim, light dots and soft eye spots.', colors: BF.colors,
    cfg: BF.cfg, variants: BF.variants, extra: function (b, f) { BF.build(b, f, f.opt); } },

  { id: 'diver', name: 'Deep Diver', mood: 'odd', note: 'A brass diving helmet with a dark window and two lights inside.', colors: [0xB98A3E, 0x2F5D73],
    cfg: { head: { r: [1.08, 1.05, 1.05] }, body: { wb: .74, wt: .5, col: 'b' }, arm: { col: 'b', hand: 'k', r: .15 }, leg: { col: 'b', r: .17, len: .26, foot: 'k' }, neck: .88,
      face: { eye: 'glow', eyeX: 13, eyeY: -2, eyeS: .8, mouth: 'none', blush: false } },
    pre: function (b, f) { f.faceOn = [b.add(f.head, b.sph(), 'K', [0, -.02, .82], [.52, .52, .25])]; },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.add(h, b.torus(.52, .08), 'a', [0, -.02, .95]);
      [[0, .5], [0, -.54], [.52, -.02], [-.52, -.02]].forEach(function (p) { b.add(h, b.sph(), 'g', [p[0], p[1], .98], .05); });
      mirror(function (s) {
        b.add(h, b.torus(.22, .05), 'a', [s * .95, 0, .1], null, [0, PI / 2, 0]);
        b.add(h, b.sph(), 'K', [s * .97, 0, .1], [.03, .18, .18]);
        b.add(B, b.cyl(.18, .7), 'g', [s * .18, .55, -.55]);
        b.add(B, b.sup(.6), 'g', [s * .2, .6, front(f, .6) + .02], [.14, .18, .06]);
        b.add(f.root, b.cyl(.2, .12), 'g', [s * f.cfg.leg.gap, .06, .05]);
      });
      b.add(B, b.sup(.6), 'a', [0, .95, 0], [.75, .2, .65]);
      b.strand(B, 0x3A3A44, [[0, 1.5, -.95], [.12, 1.3, -1.12], [.32, 1.05, -.9], [.18, 1.0, -.6]], .07);
    } },

  { id: 'jester', name: 'Jester', mood: 'odd', note: 'A painted face, a two-pointed hat with bells and a sly smile.', colors: [0x6A2C91, 0xF2B33D],
    cfg: { head: { col: 'w', r: [.95, .92, .92] }, body: { wb: .66, wt: .46 }, arm: { col: 'b', hand: 'w' }, leg: { foot: 'b' },
      face: { eye: 'sharp', eyeX: 22, eyeY: -2, eyeS: .9, mouth: 'smirk', mouthS: 1.2, mouthY: -26, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      mirror(function (s) {
        var g = new T.Group(); b.add(g, b.poly('oct'), 'k', null, [.05, .12, .02]); b.place(h, [f.headMesh], g, s * 22, -18, .01);
        var k1 = s < 0 ? 'a' : 'b', k2 = s < 0 ? 'b' : 'a';
        b.strand(h, k1, [[s * .3, .75, 0], [s * .7, 1.1, 0], [s * 1.05, 1.05, 0], [s * 1.2, .75, 0]], .22, .08);
        b.add(h, b.sph(), k2, [s * 1.22, .62, 0], .1);
        b.add(B, b.poly('oct'), 'b', [s * .15, .45, front(f, .45) + .02], [.12, .18, .04]);
      });
      b.add(h, b.partSphere(1.2), 'a', [0, 0, 0], 1.03);
      b.add(h, b.torus(.9, .1), 'b', [0, .38, 0], null, [PI / 2, 0, 0]);
      for (var i = 0; i < 8; i++) {
        var a = (i + .5) / 8 * PI * 2, d = [Math.sin(a), -.4, Math.cos(a)], r = .38;
        b.spike(B, i % 2 ? 'a' : 'b', .1, .3, [Math.sin(a) * r, .92, Math.cos(a) * r], d);
      }
    } },

  { id: 'void', name: 'Void', mood: 'odd', note: 'A small figure made of night sky, with starlight eyes and a floating ring.', colors: [0x161A33, 0xB9A4FF],
    cfg: { head: {}, body: { wb: .6, wt: .4, h: .9 }, arm: {}, leg: { len: .22, foot: 'a' }, float: .2,
      face: { eye: 'glow', eyeX: 20, eyeY: 0, eyeS: 1.2, mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body, i;
      for (i = 0; i < 12; i++) { var g = new T.Group(); b.add(g, b.sph(), 'H', null, .02 + .02 * (i % 2)); b.place(h, [f.headMesh], g, (i * 137.5) % 360 - 180, ((i * 53) % 120) - 60, .005); }
      for (i = 0; i < 8; i++) { var g2 = new T.Group(); b.add(g2, b.sph(), 'H', null, .02 + .02 * (i % 2)); b.place(B, [f.bodyMesh], g2, (i * 137.5) % 360 - 180, ((i * 53) % 80) - 40, .005, [0, .45, 0]); }
      b.add(h, b.torus(.6, .035), 'b', [0, 1.2, -.05], null, [PI / 2 - .4, 0, .15]);
      b.add(B, b.sph(), 'L', [0, .4, 0], [.62, .55, .62]);
    } },

  { id: 'cactus', name: 'Cactus', mood: 'funny', note: 'A prickly cactus in a clay pot, with one flower and a scowl.', colors: [0x5E9E5A, 0xF06292],
    cfg: { head: { r: [.85, 1.05, .85] }, body: { wb: .55, wt: .7, h: .7, col: 0xC8714A }, arm: { hide: true }, leg: { hide: true, len: 0 },
      face: { eye: 'half', eyeX: 22, eyeY: -4, eyeS: .9, brow: 'angry', browY: 12, mouth: 'frown', mouthY: -30, blush: false } },
    extra: function (b, f) {
      var h = f.head, i;
      mirror(function (s) { b.add(h, b.cap(.18, .3), 'a', [s * .95, -.1, 0], null, [0, 0, PI / 2]); b.add(h, b.cap(.17, .45), 'a', [s * 1.15, .25, 0]); });
      for (i = 1; i < 6; i++) {
        var th = i * 60 * PI / 180, pts = [];
        [-55, -28, 0, 28, 55].forEach(function (ph) { var p = ph * PI / 180; pts.push([Math.sin(th) * Math.cos(p) * .86, Math.sin(p) * 1.07, Math.cos(th) * Math.cos(p) * .86]); });
        b.strand(h, 0x4E8A4B, pts, .035);
      }
      for (i = 0; i < 16; i++) { var g = new T.Group(); b.spike(g, 'w', .025, .12, [0, 0, 0], [0, 0, 1]); b.place(h, [f.headMesh], g, (i * 67) % 360 - 180, ((i * 41) % 140) - 70, -.02); }
      for (i = 0; i < 5; i++) { var q = i * 72 * PI / 180; b.add(h, b.sph(), 'b', [Math.sin(q) * .17, 1.08, Math.cos(q) * .17], [.17, .06, .1], [0, q - PI / 2, Math.sin(0) + .0]); }
      b.add(h, b.sph(), 0xFFD54A, [0, 1.1, 0], .09);
      b.add(f.body, b.torus(.72, .09), 0xC8714A, [0, .7, 0], null, [PI / 2, 0, 0]);
    } },

  { id: 'axolotl', name: 'Axolotl', mood: 'cute', note: 'A broad flat head, a wide gentle smile, three feathery gills a side and a finned tail.', colors: AX.colors,
    cfg: AX.cfg, variants: AX.variants, extra: function (b, f) { AX.build(b, f, f.opt); } },

  { id: 'hamster', name: 'Hamster', mood: 'cute', note: 'Round cheeks full of seeds, tiny ears and a seed held tight.', colors: [0xF2B26B, 0xFFF1DE],
    cfg: { head: { r: [1.08, .92, .95] }, body: { wb: .78, wt: .62, h: .85 }, arm: { len: .28, hand: 'a' }, leg: { len: .14, foot: 'n' }, neck: .82,
      face: { eye: 'dot', eyeX: 24, eyeY: 2, mouth: 'cat', mouthY: -26, blush: true } },
    pre: function (b, f) { f.mouthOn = [b.add(f.head, b.sph(), 'b', [0, -.25, .8], [.3, .22, .2])]; },
    extra: function (b, f) {
      var h = f.head;
      mirror(function (s) {
        b.add(h, b.sph(), 'b', [s * .6, -.3, .48], [.34, .29, .3]);
        b.add(h, b.sph(), 'a', [s * .62, .72, 0], [.24, .24, .1]);
        b.add(h, b.sph(), 'n', [s * .62, .72, .05], [.14, .14, .06]);
      });
      b.add(h, b.sph(), 'n', [0, -.14, .98], .06);
      b.add(f.body, b.sph(), 'b', [0, .38, front(f, .45) * .7], [.42, .36, .18]);
      b.add(f.body, b.sup(.8), 0x7A5A3A, [0, .45, front(f, .53) + .08], [.1, .15, .06]);
    } },

  { id: 'jellyfish', name: 'Jellyfish', mood: 'cute', note: 'A floating jellyfish with a soft dome and drifting ribbons.', colors: [0x9FD8FF, 0xC59BFF],
    cfg: { head: { r: [1.05, .8, 1.05] }, body: { hide: true, h: .4 }, arm: { hide: true }, leg: { hide: true, len: 0 }, float: 1.2,
      face: { eye: 'happy', eyeX: 22, eyeY: 4, mouth: 'tiny', mouthY: -14, blush: true } },
    extra: function (b, f) {
      var h = f.head, i;
      ring(b, h, 'a', 10, -.45, 1.0, .18);
      for (i = 0; i < 6; i++) {
        var th = i * 60 * PI / 180, x = Math.cos(th) * .5, z = Math.sin(th) * .5, ph = i * 1.3, pts = [];
        for (var j = 0; j < 8; j++) { var t = j / 7; pts.push([x + Math.sin(t * 5 + ph) * .1 * t, -.55 - t * 1.5 - (i % 2) * .2 * t, z + Math.cos(t * 4 + ph) * .08 * t]); }
        b.strand(h, 'b', pts, .055, .022);
      }
      [[-40, 45], [30, 55], [60, 30], [-70, 25]].forEach(function (p) { var g = new T.Group(); b.add(g, b.sph(), 'w', null, .06); b.place(h, [f.headMesh], g, p[0], p[1], -.01); });
    } },

  { id: 'snail', name: 'Snail', mood: 'cute', note: 'A slow, happy snail with a spiral shell and eyes on stalks.', colors: [0xF4D35E, 0xB5651D],
    cfg: { head: { r: [.7, .52, .62] }, body: { wb: .4, wt: .34, h: .5 }, arm: { hide: true }, leg: { hide: true, len: 0 }, neck: .3,
      face: { eye: 'none', mouth: 'smile', mouthS: .8, mouthY: -22, blush: true } },
    extra: function (b, f) {
      var h = f.head, B = f.body, sy = .98, sz = -.5;
      b.add(B, b.cap(.3, .9), 'a', [0, .06, -.25], [1.5, 1, .62], [PI / 2, 0, 0]);
      b.add(B, b.torus(.5, .3), 'b', [0, sy, sz], [1, 1, 1.1], [0, PI / 2, 0]);
      b.add(B, b.torus(.26, .2), 'b', [.05, sy, sz], null, [0, PI / 2, 0]);
      b.add(B, b.sph(), 'b', [.1, sy, sz], .2);
      b.add(B, b.torus(.5, .31, PI * 1.3), 0x8A4A15, [0, sy, sz], [1, 1, .2], [0, PI / 2, 0]);
      b.add(B, b.torus(.26, .21, PI * 1.3), 0x8A4A15, [.05, sy, sz], [1, 1, .2], [0, PI / 2, 0]);
      mirror(function (s) {
        b.strand(h, 'a', [[s * .22, .4, 0], [s * .3, .75, 0], [s * .38, 1.02, 0]], .06);
        b.add(h, b.sph(), 'w', [s * .4, 1.1, 0], .16);
        var eye = b.eye('dot', .75, s); eye.position.set(s * .4, 1.1, .15); h.add(eye); f.eyes.push(eye.userData.lid);
      });
    } },

  { id: 'bat', name: 'Bat', mood: 'cute', note: 'A little bat with big ears, scalloped wings and two tiny fangs.', colors: [0x5B4A7A, 0xF2A7C3],
    cfg: { head: { r: [1.05, .92, .95] }, body: { wb: .62, wt: .46, h: .9 }, arm: { flat: true, len: .3 }, leg: { len: .2, r: .09, foot: 'a' },
      face: { eye: 'oval', eyeX: 23, eyeY: 0, mouth: 'fangs', mouthS: .8, mouthY: -26, blush: true } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      mirror(function (s) {
        b.add(h, b.cone(.32, .75), 'a', [s * .55, .6, 0], [1, 1, .6], [0, 0, -s * .4]);
        b.add(h, b.cone(.18, .5), 'b', [s * .55, .65, .1], [1, 1, .5], [0, 0, -s * .4]);
        var g = new T.Group(); g.position.set(s * .5, .66, -.14); g.rotation.set(0, s * .4, 0); B.add(g);
        var tips = [[1.05, .72], [1.32, .3], [1.12, -.12], [.34, -.3]], M = 0x8467AD;
        b.add(g, b.sph(), M, [s * .55, .2, 0], [.55, .45, .03]);
        tips.forEach(function (p, i) { b.add(g, b.sph(), M, [s * p[0] * .82, p[1] * .82, 0], [.3, .27, .03]); });
        tips.slice(0, 3).forEach(function (p) {
          b.strand(g, 'a', [[0, 0, .01], [s * p[0] * .86, p[1] * .86, .01]], .035, .028);
        });
      });
      b.spike(h, 'a', .1, .25, [0, .92, 0]);
      b.add(B, b.sph(), 'b', [0, .4, front(f, .4) * .7], [.3, .3, .16]);
    } },

  { id: 'sheep', name: 'Sheep', mood: 'cute', note: 'A woolly sheep with a dark face and a cloud of curls on top.', colors: [0xF5F1EA, 0x3B3540],
    cfg: { head: { col: 'b', r: [.82, .86, .85] }, body: { wb: .72, wt: .55 }, arm: { col: 'b', hand: 'b', r: .1 }, leg: { col: 'b', r: .1, foot: 'b' },
      face: { eye: 'happy', eyeCol: 'w', mouth: 'tiny', mouthCol: 'w', eyeX: 24, eyeY: -4, blush: true } },
    extra: function (b, f) {
      var h = f.head, i;
      [[0, .72, 0, .32], [.35, .62, .1, .26], [-.35, .62, .1, .26], [.2, .65, -.3, .27], [-.2, .65, -.3, .27], [0, .55, .4, .24]].forEach(function (p) { b.add(h, b.sph(), 'a', [p[0], p[1], p[2]], p[3]); });
      for (i = 0; i < 10; i++) { var g = new T.Group(); b.add(g, b.sph(), 'a', null, .28); b.place(f.body, [f.bodyMesh], g, i * 36, i % 2 ? 20 : -15, -.1, [0, .5, 0]); }
      mirror(function (s) { b.add(h, b.sph(), 'b', [s * .9, .25, 0], [.3, .12, .1], [0, 0, -s * .4]); });
    } }
);
Chibi.designs.slice(-13).forEach(function (d) { /* ids kept as in the spec */ });
})();
