/*
  More character designs for the character boards: the first batch of the
  less-cute line-up (stoic and cool). Load after chibi-kit.js. Each entry has
  the same shape as the kit's own designs, plus a mood. The part helpers are
  listed in the comment above them in chibi-kit.js. Nothing here is decided.
*/
(function () {
'use strict';
var T = THREE, PI = Math.PI, U = Chibi.util, front = U.front, decal = U.decal;
function mirror(fn) { [-1, 1].forEach(fn); }

Chibi.designs.push(
  { id: 'knight', name: 'Sentinel', mood: 'stoic', note: 'A helmeted guard with a glowing eye slit. Says little, misses nothing.', colors: [0x8A94A6, 0x7A2E3A],
    cfg: { head: { shape: 'super', e: .8, r: [.92, 1, .95] }, body: { wb: .7, wt: .5 }, arm: { hand: 'k', r: .14 }, leg: { col: 'k', foot: 'a' }, pose: { armL: .35, armR: .35 },
      face: { eye: 'glow', eyeX: 13, eyeY: 2, eyeS: .75, glowCol: 0xFFC46B, mouth: 'none', blush: false } },
    pre: function (b, f) {
      f.faceOn = [decal(b, f.head, [f.headMesh], 'K', [0, 0, 0], 0, 2, 30, 4.5, .006)];
    },
    extra: function (b, f) {
      var h = f.head;
      b.add(h, b.cap(.045, .5), 'a', [0, -.06, .935], null, [-.1, 0, 0]);
      [10, 18, 26].forEach(function (y) { mirror(function (s) { var g = new T.Group(); b.add(g, b.sph(), 'K', null, .03); b.place(h, [f.headMesh], g, s * y, -32, 0); }); });
      b.strand(h, 'b', [[0, 1.0, .3], [0, 1.12, 0], [0, 1.08, -.3], [0, .95, -.55], [0, .75, -.75]], .16, .11);
      b.add(h, b.torus(.78, .07), 'a', [0, -.72, 0], null, [PI / 2, 0, 0]);
      mirror(function (s) { b.add(f.body, b.sph(), 'a', [s * .55, .86, 0], [.3, .22, .32]); });
      var z = front(f, .45) * .85;
      b.add(f.body, b.sup(.5), 'b', [0, .42, z], [.34, .42, .12]);
      b.add(f.body, b.poly('oct'), 'G', [0, .52, z + .12], [.08, .11, .04]);
      b.band(f, .3, .06, 'k');
    } },

  { id: 'wanderer', name: 'Wanderer', mood: 'cool', note: 'A hooded traveller with a staff. Only two small lights show under the hood.', colors: [0x5F6F52, 0xD9A441],
    cfg: { head: { col: 'c' }, body: { wb: .74, wt: .42, h: 1.05 }, arm: { hand: 'c' }, leg: { col: 'k', foot: 'k', len: .24 },
      face: { eye: 'glow', eyeX: 16, eyeY: -6, eyeS: .95, glowCol: 0xD8F7E6, mouth: 'none', blush: false } },
    pre: function (b, f) {
      var hood = b.partSphere(2.47), rot = [-PI / 2 + .3, 0, 0];
      b.add(f.head, hood, 'a', [0, .04, -.04], [1.13, 1.13, 1.13], rot);
      b.add(f.head, hood, 'B:' + 0x3A4433, [0, .04, -.04], [1.13, 1.13, 1.13], rot);
      f.faceOn = [decal(b, f.head, [f.headMesh], 'K', [0, 0, 0], 0, -14, 54, 52, .006)];
    },
    extra: function (b, f) {
      b.add(f.head, b.cone(.28, .6), 'a', [0, .55, -1.0], null, [-2.5, 0, 0]);
      b.sheet(f.body, 'a', 'a', .5, .82, 1.15, 220, [0, .5, 0]);
      b.add(f.body, b.sup(.5), 'b', [.56, .3, .12], [.08, .16, .18]);
      b.add(f.body, b.cap(.03, 1.1), 'b', [0, .55, front(f, .55) + .02], null, [0, 0, .75]);
      b.add(f.body, b.cyl(.04, 1.8), 0x7A5A3A, [-.74, .6, .05]);
      b.add(f.body, b.sph(), 'b', [-.74, 1.52, .05], .09);
    } },

  { id: 'pilot', name: 'Pilot', mood: 'cool', note: 'A leather flying cap, goggles pushed up and a scarf. Relaxed and confident.', colors: [0x7B4B2A, 0xD8D2C4],
    cfg: { head: { col: 'c' }, body: { col: 0x55613F }, arm: { col: 0x55613F, hand: 'k' }, leg: { col: 0x4A4F3A, foot: 'k' },
      face: { eye: 'half', eyeX: 21, eyeY: -10, eyeS: .9, brow: 'flat', browY: 12, mouth: 'smirk', mouthY: -30, blush: false } },
    extra: function (b, f) {
      var h = f.head;
      var cap = b.add(h, b.partSphere(1.85), 'a', [0, .02, -.02], [1.05, 1.03, 1.04], [-.62, 0, 0]);
      mirror(function (s) { b.add(h, b.sph(), 'a', [s * .86, -.42, .12], [.16, .26, .2], [0, 0, s * .15]); });
      b.add(h, b.torus(1.04, .04), 'k', [0, .29, -.09], null, [PI / 2 - .3, 0, 0]);
      h.updateMatrixWorld(true);
      mirror(function (s) {
        var g = new T.Group();
        b.add(g, b.torus(.17, .05), 'g'); b.add(g, b.sph(), 'I:' + 0xF2B65A, null, [.15, .15, .03]);
        b.place(h, [cap], g, s * 20, 34, .03);
      });
      var y = .8, r = f.bodyR(y);
      b.add(f.body, b.torus(r, .12), 'b', [0, y * f.bodyH, 0], [1, 1, f.bodyD], [PI / 2, 0, 0]);
      b.add(f.body, b.cap(.11, .38), 'b', [.2, .55, -f.bodyR(.55) * f.bodyD - .04], [1.3, 1, .4], [-.15, 0, .35]);
      b.add(f.body, b.cap(.015, .6), 'g', [0, .5, front(f, .5) + .01]);
    } },

  { id: 'detective', name: 'Detective', mood: 'cool', note: 'A tall figure in a trench coat and brimmed hat. Quiet and watchful.', colors: [0xA88B5E, 0x3B3F4C],
    cfg: { head: { col: 'c', r: [.72, .72, .72] }, body: { wb: .6, wt: .46, h: 1.6 }, arm: { hand: 'c', len: .8, r: .1 }, leg: { len: .7, r: .1, gap: .18, col: 'b', foot: 'k' }, pose: { armL: .15, armR: .15 },
      face: { eye: 'half', eyeX: 20, eyeY: -6, eyeS: .75, mouth: 'flat', mouthS: .8, mouthY: -30, blush: false } },
    extra: function (b, f) {
      var h = f.head;
      var hat = new T.Group(); hat.position.set(0, .3, 0); hat.rotation.x = .14; h.add(hat);
      b.add(hat, b.cyl(1.0, .04), 'b');
      b.add(hat, b.cyl(.71, .3), 'b', [0, .14, -.02]);
      b.add(hat, b.sup(.7), 'b', [0, .3, -.02], [.71, .2, .71]);
      b.add(hat, b.cyl(.72, .09), 'k', [0, .07, -.02]);
      b.add(h, b.partSphere(1.8), 0x3A2E28, [0, 0, 0], b.low ? .77 : .735, [-PI / 2 - .2, 0, 0]);
      b.sheet(f.body, 'a', 0x8F7550, .52, .42, .32, 290, [0, 1.3, 0], null, [1, 1, f.bodyD]);
      b.sheet(f.body, 'a', 'a', .55, .72, .7, 330, [0, .2, 0]);
      b.band(f, .5, .06, 0x7C6440);
      b.add(f.body, b.sup(.6), 'g', [0, .8, front(f, .5) + .03], [.07, .06, .02]);
      [.95, 1.15].forEach(function (y) { mirror(function (s) { b.add(f.body, b.sph(), 'k', [s * .12, y, front(f, y / 1.6) + .01], .03); }); });
    } },

  { id: 'punk', name: 'Punk', mood: 'cool', note: 'A pink mohawk, a studded collar and a smirk.', colors: [0x2B2D35, 0xFF3E8A],
    cfg: { head: { col: 'c' }, body: { wb: .68, wt: .5 }, arm: { hand: 'c' }, leg: { col: 0x3A4A7A, foot: 'k' },
      face: { eye: 'half', eyeX: 22, eyeY: -6, eyeS: .9, brow: 'angry', browY: 13, mouth: 'smirk', mouthY: -28, blush: false } },
    extra: function (b, f) {
      var h = f.head;
      var ridge = [];
      for (var d = 40; d <= 165; d += 25) { var p = d * PI / 180; ridge.push([0, .95 * Math.sin(p), .95 * Math.cos(p)]); }
      b.strand(h, 'b', ridge, .1);
      [50, 72, 94, 116, 138, 160].forEach(function (d, i) {
        var p = d * PI / 180, q = (d + 22) * PI / 180;
        b.spike(h, 'b', .15, [.42, .52, .56, .54, .48, .4][i], [0, .88 * Math.sin(p), .88 * Math.cos(p)], [0, Math.sin(q), Math.cos(q)]).scale.x = .45;
      });
      mirror(function (s) { b.add(h, b.torus(.06, .015), 'g', [s * .98, -.25, .05], null, [0, PI / 2, 0]); });
      var cy = .78, cr = f.bodyR(cy) * .98, D = f.bodyD;
      b.add(f.body, b.torus(cr, .07), 'k', [0, cy * f.bodyH, 0], [1, 1, D], [PI / 2, 0, 0]);
      for (var i = 0; i < 8; i++) { var a = (i - 3.5) * PI / 7.5, dir = [Math.sin(a), 0, Math.cos(a) * D]; b.spike(f.body, 'g', .04, .1, [dir[0] * (cr + .05), cy * f.bodyH, dir[2] * (cr + .05)], dir); }
      b.add(f.body, b.sup(.5), 'w', [0, .55, front(f, .55) * .9], [.22, .38, .08]);
      mirror(function (s) { [-.08, 0, .08].forEach(function (z) { b.add(f.body, b.sph(), 'g', [s * .42, .82, z], .03); }); });
    } },

  { id: 'stag', name: 'Stag', mood: 'stoic', note: 'A deer with branching antlers and a calm, steady gaze.', colors: [0x8C6A4E, 0xEFE3CF],
    cfg: { head: { r: [.84, .92, .92] }, body: { wb: .68, wt: .48, h: 1.05 }, arm: { hand: 'k' }, leg: { foot: 'k' }, pose: { armL: .3 },
      face: { eye: 'pupilLid', eyeX: 30, eyeY: 6, eyeS: .9, mouth: 'none', blush: false } },
    pre: function (b, f) { f.mouthOn = [b.add(f.head, b.sph(), 'b', [0, -.42, .6], [.3, .27, .48], [.25, 0, 0])]; },
    extra: function (b, f) {
      var h = f.head, A = 0xD8C9A8;
      b.add(h, b.sph(), 'D', [0, -.36, 1.02], [.1, .07, .07]);
      mirror(function (s) {
        b.add(h, b.sph(), 'a', [s * .88, .3, -.05], [.16, .36, .07], [.2, 0, -s * 1.3]);
        b.add(h, b.sph(), 'b', [s * .88, .3, -.01], [.09, .24, .04], [.2, 0, -s * 1.3]);
        b.strand(h, A, [[s * .3, .75, -.05], [s * .5, 1.15, -.1], [s * .75, 1.5, -.15], [s * .7, 1.85, -.2]], .05, .03);
        b.strand(h, A, [[s * .5, 1.15, -.1], [s * .35, 1.45, .05]], .035);
        b.strand(h, A, [[s * .75, 1.5, -.15], [s * 1.05, 1.7, -.1]], .03);
      });
      b.add(f.body, b.sph(), 'b', [0, .7, front(f, .7) * .7], [.36, .32, .18]);
      [[.2, .6], [-.25, .7], [.1, .82], [-.08, .55]].forEach(function (q) { var y = q[1]; b.add(f.body, b.sph(), 'w', [q[0], y, -front(f, y / f.bodyH) * .95], .05); });
    } },

  { id: 'golem', name: 'Golem', mood: 'stoic', note: 'A heavy stone giant with a glowing rune on its chest. Slow and loyal.', colors: [0x8D877C, 0x6FE3C1],
    cfg: { head: { shape: 'super', e: .45, r: [.55, .45, .5] }, body: { shape: 'super', e: .45, wb: .95, h: 1.5, d: .75 }, arm: { r: .24, len: .85 }, leg: { r: .24, len: .4, gap: .4, foot: 'a' }, neck: .97, pose: { armL: .12, armR: .12 },
      face: { eye: 'slit', eyeX: 20, eyeY: 2, eyeS: .8, mouth: 'none', blush: false } },
    pre: function (b, f) {
      b.add(f.head, b.sup(.5), 'a', [0, .18, .38], [.5, .1, .15]);
      f.faceOn = [decal(b, f.head, [f.headMesh], 'K', [0, 0, 0], 0, 3, 34, 8, .004)];
    },
    extra: function (b, f) {
      var B = f.body, z = .725;
      mirror(function (s) { b.add(B, b.sup(.5), 'a', [s * .95, 1.35, 0], [.38, .32, .38]); });
      b.add(B, b.cap(.03, .25), 'I', [0, .95, z]);
      b.add(B, b.cap(.03, .18), 'I', [-.09, 1.02, z], null, [0, 0, .7]);
      b.add(B, b.cap(.03, .18), 'I', [.09, 1.02, z], null, [0, 0, -.7]);
      decal(b, B, [f.bodyMesh], 'K', [0, .98, 0], 0, 0, 16, 16, .004);
      [[B, [-.7, 1.6, 0]], [B, [.75, 1.58, .05]], [f.head, [.15, .45, 0]]].forEach(function (m) { b.add(m[0], b.sph(), 0x6E8B3D, m[1], [.25, .08, .2]); });
      [[.3, .5, .4, z], [-.4, .3, -.6, z], [.45, 1.32, 1.2, z], [-.3, .9, .5, -z], [.35, .45, -.8, -z]].forEach(function (c) { b.add(B, b.cap(.012, .25), 'K', [c[0], c[1], c[3]], null, [0, 0, c[2]]); });
    } },

  { id: 'elder', name: 'Old Tree', mood: 'stoic', note: 'An old tree spirit with bark skin, a leafy crown and closed, patient eyes.', colors: [0x6B4F3A, 0x6FAF5B],
    cfg: { head: { r: [.82, .95, .82] }, body: { wb: .66, wt: .6, h: 1.15 }, arm: { r: .1, len: .55 }, leg: { r: .18, len: .18, foot: 'a' }, pose: { armL: .55, armR: .55 },
      face: { eye: 'line', eyeX: 20, eyeY: 0, eyeS: 1.1, brow: 'thick', browCol: 0x3E2C20, mouth: 'none', blush: false } },
    pre: function (b, f) {
      f.faceOn = [decal(b, f.head, [f.headMesh], 0x8C6C50, [0, 0, 0], 0, -6, 34, 30, .006)];
    },
    extra: function (b, f) {
      var h = f.head, R = 0x4E3828, A = f.cfg.arm, dk = U.mix(f.b.colors[1], 0x1E3A1A, .3).getHex();
      for (var th = 30; th < 360; th += 60) decal(b, f.body, [f.bodyMesh], R, [0, .55, 0], th, 0, 3, 32, .006);
      [40, 140, 180, 220, 320].forEach(function (d) { decal(b, h, [f.headMesh], R, [0, 0, 0], d, 8, 2.5, 36, .006); });
      [[[0, 1.02, -.05], .52, 'b'], [[.45, .88, .05], .4, dk], [[-.45, .88, .05], .4, dk], [[0, .9, .38], .36, 'b'], [[0, .9, -.45], .42, dk],
       [[.32, 1.22, .18], .34, 'b'], [[-.32, 1.22, .18], .34, 'b'], [[.4, .95, -.35], .36, 'b'], [[-.4, .95, -.35], .36, 'b']].forEach(function (q) { b.add(h, b.sph(), q[2], q[0], q[1]); });
      [[0, -.72, .44, .27], [-.2, -.62, .52, .14], [.2, -.62, .52, .14]].forEach(function (q) { b.add(h, b.sph(), 0x7F9A5A, [q[0], q[1], q[2]], [q[3], q[3] * 1.35, q[3] * .7]); });
      f.arms.forEach(function (g) { b.add(g, b.cap(.04, .25), 'a', [.08, -A.len - .15, 0], null, [0, 0, .6]); });
      var L = f.cfg.leg;
      mirror(function (s) { [-1, 0, 1].forEach(function (k) { b.add(f.root, b.cap(.05, .25), 'a', [s * L.gap + k * .1, .06, .1], null, [.9, 0, s * .9 * (k || 1)]); }); });
    } },

  { id: 'sage', name: 'Sage', mood: 'stoic', note: 'A calm figure in a plain robe, eyes closed, with two pebbles floating beside it.', colors: [0xE4D9C3, 0xB5543A],
    cfg: { head: { col: 0xE9BE98 }, body: { wb: .8, wt: .44, h: 1.1 }, arm: { hand: 0xE9BE98 }, leg: { len: .14, foot: 'k' }, pose: { armL: .25, armR: .25 },
      face: { eye: 'line', eyeX: 21, eyeY: -6, brow: 'sad', browCol: 0x3B3440, browS: 1.1, mouth: 'flat', mouthS: .7, mouthY: -28, blush: false } },
    extra: function (b, f) {
      var h = f.head, HR = 0x3B3440, A = f.cfg.arm;
      b.add(h, b.partSphere(1.45), HR, null, 1.02, [-.5, 0, 0]);
      b.add(h, b.sph(), HR, [0, 1.02, -.1], .26);
      b.add(h, b.cap(.025, .5), 'b', [0, 1.04, -.1], null, [0, 0, PI / 2]);
      b.add(f.body, b.cap(.07, 1.1), 'b', [0, .6, front(f, .6) + .03], null, [0, 0, .7]);
      b.band(f, .35, .06, 'b');
      f.arms.forEach(function (g) { b.add(g, b.cone(.2, .42), 'a', [0, -A.len - .02, 0]); });
      b.add(f.body, b.sup(.6), 0x8A8794, [-.98, 1.1, .2], [.13, .09, .11]);
      b.add(f.body, b.sup(.6), 0x6F6C7A, [-1.1, 1.38, .12], [.09, .07, .08]);
    } }
);
})();
