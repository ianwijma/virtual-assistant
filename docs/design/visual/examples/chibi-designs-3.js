/*
  More character designs for the character boards: spooky, elegant and funny
  characters. Load after chibi-kit.js and chibi-designs-2.js. Each entry has
  the same shape as the kit's own designs, plus a mood. Nothing here is decided.
*/
(function () {
'use strict';
var T = THREE, PI = Math.PI, U = Chibi.util, front = U.front, decal = U.decal;
function mirror(fn) { [-1, 1].forEach(fn); }
function rad(d) { return d * PI / 180; }

Chibi.designs.push(
  { id: 'lantern', name: 'Lantern Spirit', mood: 'spooky', note: 'A glowing paper lantern with one big eye and a long tongue.', colors: [0xF2E3C6, 0xE0523A],
    cfg: { head: { r: [.95, 1.1, .95], col: 'G' }, body: { wb: .5, wt: .36, h: .7, col: 'k' }, arm: { col: 'k', hand: 'a', len: .36 },
      leg: { len: .18, col: 'k', foot: 'b' }, face: { eye: 'none', mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head;
      [-.66, -.33, 0, .33, .66].forEach(function (y) { b.add(h, b.torus(.95 * Math.sqrt(1 - Math.pow(y / 1.1, 2)) + .01, .025), 'k', [0, y, 0], null, [PI / 2, 0, 0]); });
      b.add(h, b.cyl(.42, .14), 'b', [0, 1.12, 0]);
      b.add(h, b.cyl(.48, .14), 'b', [0, -1.1, 0]);
      b.add(h, b.torus(.12, .025), 'k', [0, 1.32, 0]);
      var eye = b.eye('pupil', 2.0, 1); b.place(h, [f.headMesh], eye, 0, 18, .012); f.eyes.push(eye.userData.lid);
      b.place(h, [f.headMesh], b.mouth('open', 2.2), 0, -28, .014);
      b.strand(h, 'T', [[0, -.52, .9], [0, -.78, .9], [0, -1.0, .86]], .1, .08).scale.z = .45;
    } },

  { id: 'doctor', name: 'Night Doctor', mood: 'spooky', note: 'A long-beaked mask, round glass eyes and a wide hat. Old-world and eerie.', colors: [0x2E2A33, 0xC9A86A],
    cfg: { head: { r: [.92, .92, .92], col: 0x5A5468 }, body: { wb: .72, wt: .44, h: 1.15, col: 0x4C4659 }, arm: { hand: 'k', col: 0x4C4659 }, leg: { col: 'k', foot: 'k', len: .22 },
      pose: { armL: .3 }, face: { eye: 'lens', eyeX: 24, eyeY: 8, eyeS: 1, mouth: 'none', blush: false } },
    pre: function (b, f) { f.faceOn = [b.add(f.head, b.sph(), 0xE9E1CF, [0, -.05, .38], [.8, .78, .62])]; },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.add(h, b.cone(.3, 1.1), 0xE9E1CF, [0, -.2, .8], [1, 1, .85], [1.75, 0, 0]);
      b.add(h, b.cyl(1.25, .05), 'a', [0, .55, 0], null, [-.12, 0, 0]);
      b.add(h, b.cyl(.6, .55), 'a', [0, .82, 0], null, [-.12, 0, 0]);
      b.add(h, b.cyl(.615, .1), 'b', [0, .62, 0], null, [-.12, 0, 0]);
      b.sheet(B, 0x4C4659, 0x2E2A33, .55, .45, .4, 260, [0, 1.05, 0]);
      b.sheet(B, 0x4C4659, 0x2E2A33, .62, .85, .5, 360, [0, .2, 0]);
      b.add(h, b.torus(.865, .028), 'b', [0, -.3, 0], null, [PI / 2, 0, 0]);
      b.add(h, b.sph(), 'b', [0, -.3, -.88], [.07, .07, .035]);
      [.45, .6, .75].forEach(function (y) { b.add(B, b.sph(), 'b', [0, y, front(f, y) + .01], .035); });
      b.add(B, b.cyl(.03, 1.5), 0x1C1C22, [-.74, .4, .12]);
      b.add(B, b.sph(), 'b', [-.74, 1.15, .12], .07);
    } },

  { id: 'oni', name: 'Ogre Mask', mood: 'spooky', note: 'A red folk-tale ogre with gold horns, fangs and a fierce frown.', colors: [0xD9463B, 0xF2C14E],
    cfg: { head: { r: [1.05, .95, .95] }, body: { wb: .74, wt: .5 }, arm: { hand: 'a', r: .15 }, leg: { col: 'k', foot: 'k' },
      face: { eye: 'angry', eyeX: 22, eyeY: 0, eyeS: 1.1, brow: 'thick', browY: 14, mouth: 'fangs', mouthS: 1.4, mouthY: -26, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      mirror(function (s) { b.add(h, b.cone(.16, .5), 'b', [s * .45, .78, .1], null, [0, 0, -s * .3]); });
      [[0, .85, -.3], [.4, .75, -.4], [-.4, .75, -.4], [.7, .4, -.4], [-.7, .4, -.4]].forEach(function (p) { b.spike(h, 'k', .22, .5, p); });
      b.add(h, b.sph(), 'a', [0, -.08, .95], [.12, .09, .08]);
      b.band(f, .28, .07, 'b');
      [-.2, -.07, .07, .2].forEach(function (x) { b.add(B, b.cap(.03, .14), 'k', [x, .28, front(f, .28) + .05]); });
    } },

  { id: 'skeleton', name: 'Bones', mood: 'spooky', note: 'A friendly skeleton with glowing eye sockets and a toothy grin.', colors: [0xEDE6D3, 0x2B2F3A],
    cfg: { head: { r: [.95, .9, .9] }, body: { wb: .46, wt: .34, h: .95, col: 'b' }, arm: { r: .06, len: .5 },
      leg: { r: .065, len: .32, foot: 'a' },
      face: { eye: 'holeGlow', glowCol: 0x7DF2C8, eyeX: 21, eyeY: 2, eyeS: 1.5, mouth: 'grin', mouthS: 1.1, mouthY: -30, blush: false } },
    pre: function (b, f) { f.mouthOn = [b.add(f.head, b.sph(), 'a', [0, -.52, .32], [.55, .32, .5])]; },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      var n = new T.Group(); b.add(n, b.cone(.06, .12), 'K', null, [1, 1, .3]); b.place(h, [f.headMesh], n, 0, -14, 0);
      [.45, .58, .71, .84].forEach(function (t) { b.add(B, b.torus(f.bodyR(t) * 1.02, .035, PI), 'a', [0, t * .95, 0], [1, f.bodyD, 1], [PI / 2, 0, 0]); });
      b.add(B, b.cap(.05, .9), 'a', [0, .5, -front(f, .5) * 1.0]);
      [.4, .5, .6, .7, .8].forEach(function (y) { b.add(B, b.sph(), 'a', [0, y, -front(f, y) * 1.02], [.07, .04, .05]); });
      mirror(function (s) { b.add(h, b.sph(), 'b', [s * .66, -.42, .22], [.07, .09, .07]); });
      b.add(B, b.sph(), 'a', [0, .08, 0], [.36, .14, .3]);
      mirror(function (s) { b.add(B, b.sph(), 'a', [s * f.bodyR(.7) * .86, .67, 0], .09); });
    } },

  { id: 'raven', name: 'Raven', mood: 'spooky', note: 'A black bird with heavy gold eyes, a sharp beak and a silver charm.', colors: [0x25262E, 0x9AA3B8],
    cfg: { head: { r: [.95, .92, .95], col: 0x4A4E66 }, body: { wb: .7, wt: .48, col: 0x4A4E66 }, arm: { flat: true, len: .62, r: .15, col: 0x30324A, hand: 0x30324A }, leg: { col: 0x6A6A78, r: .05, len: .3, foot: 0x6A6A78 },
      face: { eye: 'pupilLid', scleraCol: 0xE3C86A, lidCol: 0x4A4E66, eyeX: 24, eyeY: 6, eyeS: 1.05, mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body, BK = 0x7C7C8C;
      b.add(h, b.cone(.23, 1.0), BK, [0, -.04, .7], [1, .8, 1], [PI / 2 + .06, 0, 0]);
      b.add(h, b.cone(.17, .72), 0x626272, [0, -.2, .72], [1, .6, 1], [PI / 2 + .22, 0, 0]);
      for (var a = -150; a <= 150; a += 50) { var r = rad(a); b.spike(B, 'a', .16, .5, [.46 * Math.sin(r), .98, .46 * Math.cos(r)], [Math.sin(r), -.5, Math.cos(r)]); }
      [[0, .75, -.78], [.2, .66, -.8], [-.2, .66, -.8]].forEach(function (p) { b.spike(h, 'a', .12, .5, p, [0, .5, -1]); });
      b.add(B, b.torus(.07, .02), 'b', [0, .62, front(f, .62) + .03]);
      b.add(B, b.sph(), 'I', [0, .55, front(f, .55) + .04], .05);
      [-.35, 0, .35].forEach(function (z) { b.add(B, b.cap(.12, .8), 'a', [Math.sin(z) * .6, .3, -front(f, .2) - .25], [1.7, 1, .45], [-1.6, 0, z]); });
    } },

  { id: 'scarecrow', name: 'Scarecrow', mood: 'spooky', note: 'A stitched sack face, a floppy hat and straw poking out everywhere.', colors: [0xC9A66B, 0x5B7A3A],
    cfg: { head: { r: [1, .95, .95] }, body: { col: 'b', wb: .6, wt: .46 }, arm: { col: 'b', hand: 0xE3C46A, r: .1, len: .55 },
      leg: { col: 0x4A5A7A, foot: 0xE3C46A }, pose: { armL: 1.45, armR: 1.45 },
      face: { eye: 'cross', eyeX: 22, eyeY: 2, eyeS: 1.1, mouth: 'stitch', mouthS: 1.2, mouthY: -26, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body, S = 0xE3C46A;
      b.add(h, b.torus(.35, .05), 0x8A6A3A, [0, -.82, 0], null, [PI / 2, 0, 0]);
      b.add(h, b.cyl(1.25, .05), 0x6B5A3A, [0, .6, 0], null, [.15, 0, -.12]);
      b.add(h, b.cone(.6, .7), 0x6B5A3A, [0, .62, 0], null, [.15, 0, -.12]);
      [[.95, .35, .2], [-.95, .35, .2], [.95, .35, -.2], [-.95, .35, -.2], [.8, .45, .45], [-.8, .45, .45], [.85, .3, -.5], [-.85, .3, -.5]].forEach(function (p) { b.spike(h, S, .07, .5, p); });
      [[.22, .92, .15], [-.22, .92, .15], [0, .92, -.25]].forEach(function (p) { b.spike(B, S, .06, .4, p, [p[0] * 2, 1, p[2] * 2]); });
      mirror(function (s) { b.add(h, b.sph(), 'b', [s * .5, .62, .55], [.16, .12, .04], [-.3, s * .6, 0]); b.spike(f.root, S, .06, .3, [s * .2, .3, 0], [s * .6, -1, .3]); });
      f.arms.forEach(function (g) { [-.4, 0, .4].forEach(function (z) { b.spike(g, S, .04, .22, [0, -.65, 0], [0, -1, z]); }); });
      b.add(B, b.sph(), 0xC9A66B, [.15, .5, front(f, .5) + .01], [.12, .12, .03]);
    } },

  { id: 'android', name: 'Android', mood: 'elegant', note: 'A tall, smooth figure with a single line of light for a face.', colors: [0xE9ECF1, 0x46D2E8],
    cfg: { head: { shape: 'super', e: .9, r: [.6, .72, .64] }, body: { h: 1.75, wb: .42, wt: .5, d: .75 },
      arm: { len: .95, r: .075, hand: 'g' }, leg: { len: .95, r: .09, gap: .17, col: 'g' }, neck: 1.0,
      pose: { armL: .18, armR: .18 }, face: { eye: 'none', mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.add(B, b.cyl(.12, .35), 'g', [0, 1.78, 0]);
      b.add(h, b.sup(.4), 'K', [0, .02, .36], [.5, .13, .32]);
      b.add(h, b.cap(.025, .62), 'I', [0, .03, .69], null, [0, 0, PI / 2]);
      mirror(function (s) {
        b.add(h, b.cyl(.13, .05), 'g', [s * .6, 0, 0], null, [0, 0, PI / 2]);
        b.add(h, b.torus(.09, .015), 'I', [s * .63, 0, 0], null, [0, PI / 2, 0]);
        b.add(B, b.sph(), 'g', [s * f.bodyR(.7) * .86, 1.24, 0], .12);
      });
      b.add(B, b.sph(), 'I', [0, 1.35, front(f, .77) + .01], [.06, .06, .03]);
      b.band(f, .45, .025, 'g');
      b.add(B, b.torus(.09, .018), 'g', [0, 1.1, -front(f, .62) - .005]);
      b.add(B, b.sph(), 'I', [0, 1.1, -front(f, .62) - .012], [.05, .05, .02]);
    } },

  { id: 'wizard', name: 'Wizard', mood: 'elegant', note: 'A calm old wizard with a tall bent hat, a white beard and a glowing staff.', colors: [0x34307A, 0xE8C35A],
    cfg: { head: { col: 'c', r: [.9, .88, .88] }, body: { wb: .82, wt: .42, h: 1.35 }, arm: { hand: 'c', len: .55 },
      leg: { len: .16, foot: 'k' }, neck: .92, pose: { armR: .3 },
      face: { eye: 'half', eyeX: 22, eyeY: -4, eyeS: .85, brow: 'thick', browY: 13, browCol: 'w', mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      var hat = new T.Group(); hat.position.set(0, 0, 0); hat.rotation.set(-.1, 0, .06); h.add(hat);
      b.add(hat, b.cyl(1.2, .05), 'a', [0, .48, 0]);
      b.add(hat, b.cone(.75, 1.15), 'a', [0, .5, 0]);
      b.add(hat, b.cone(.37, .62), 'a', [0, 1.5, 0], null, [0, 0, -.4]);
      b.add(hat, b.cone(.17, .5), 'a', [.22, 2.04, 0], null, [0, 0, -1.9]);
      b.add(hat, b.cyl(.72, .12), 'b', [0, .56, 0]);
      b.add(h, b.poly('oct'), 'b', [0, .6, .74], .1);
      b.add(h, b.cone(.55, 1.1), 'w', [0, -.35, .45], [1, 1, .6], [PI, 0, 0]);
      mirror(function (s) { b.add(h, b.sph(), 'w', [s * .16, -.28, .86], [.22, .08, .08], [0, 0, s * .3]); });
      b.add(h, b.sph(), 'c', [0, -.12, .92], .1);
      b.add(B, b.cyl(.04, 2.3), 0x6B4A2E, [-.86, .85, .12], null, [0, 0, .13]);
      b.add(B, b.sph(), 'I', [-1.01, 1.99, .12], .14);
      b.add(B, b.sph(), 'L', [-1.01, 1.99, .12], .26);
      b.band(f, .04, .05, 'b');
    } },

  { id: 'heron', name: 'Heron', mood: 'elegant', note: 'A slender wading bird on long legs, with a long beak and trailing plumes.', colors: [0xC9D3DE, 0xE8A33D],
    cfg: { head: { r: [.5, .48, .55], col: 'w' }, body: { shape: 'super', e: .9, wb: .62, h: .9, d: 1.3 }, arm: { wing: true, len: .78, r: .22 },
      leg: { len: 1.05, r: .035, gap: .12, col: 'b', foot: 'b' }, neck: 2.0, pose: { armL: .14, armR: .14 },
      face: { eye: 'sharp', eyeX: 32, eyeY: 6, eyeS: .6, mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.strand(B, 'w', [[0, .8, .3], [0, 1.25, .42], [0, 1.65, .25], [0, 2.0, .12]], .11);
      b.add(h, b.cone(.12, .9), 'b', [0, -.05, .45], null, [PI / 2, 0, 0]);
      b.add(h, b.cap(.025, .6), 'k', [0, .25, -.45], null, [-1.1, 0, 0]);
      b.add(h, b.cap(.025, .6), 'k', [.05, .2, -.45], null, [-1.3, 0, .1]);
      b.add(B, b.cone(.3, .5), 'a', [0, .35, -.75], null, [-1.9, 0, 0]);
      [-.25, 0, .25].forEach(function (z) { b.add(h, b.cap(.03, .7), 'w', [z * .5, .08, -.62], null, [-1.45, 0, z]); });
      mirror(function (s) { b.add(f.root, b.sph(), 'b', [s * .12, .6, 0], .055); });
      f.arms.forEach(function (g) { b.add(g, b.sph(), 0x56606E, [0, -.98, 0], [.17, .2, .12]); });
      mirror(function (s) { [-.5, 0, .5].forEach(function (r) { b.add(f.root, b.cap(.02, .22), 'b', [s * .12, .03, .12], null, [PI / 2, r, 0]); }); });
    } },

  { id: 'vampire', name: 'Count', mood: 'elegant', note: 'A pale aristocrat in a high-collared cape with a red lining. Polite, with fangs.', colors: [0x1E1B2A, 0xB3122E],
    cfg: { head: { col: 0xE6E2EA, r: [.7, .75, .72] }, body: { wb: .58, wt: .5, h: 1.55 }, arm: { hand: 0xE6E2EA, len: .75, r: .09 },
      leg: { len: .65, r: .09, gap: .17, foot: 'k' }, pose: { armL: .2, armR: .2 },
      face: { eye: 'sharp', eyeCol: 'b', eyeX: 21, eyeY: -2, eyeS: .75, brow: 'flat', browY: 12, mouth: 'fangs', mouthS: .8, mouthY: -28, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.add(h, b.partSphere(1.2), 'k', [0, .03, -.04], [.74, .79, .76], [-.3, 0, 0]);
      b.add(h, b.cone(.12, .25), 'k', [0, .62, .5], null, [2.5, 0, 0]);
      mirror(function (s) { b.add(h, b.cone(.1, .3), 0xE6E2EA, [s * .68, 0, 0], null, [0, 0, -s * 1.35]); });
      b.sheet(B, 'a', 'b', .45, .95, 1.7, 250, [0, .82, 0]);
      b.sheet(B, 'a', 'b', .86, .46, .62, 200, [0, 1.7, -.05]);
      b.sheet(B, 'b', 'b', .952, .96, .1, 250, [0, .05, 0]);
      b.add(B, b.sup(.5), 'b', [0, 1.1, front(f, .71) * .95], [.22, .4, .08]);
      b.add(B, b.sph(), 'w', [0, 1.45, front(f, .93) + .04], [.12, .1, .08]);
    } },

  { id: 'grump', name: 'Grumble', mood: 'funny', note: 'A stout mossy creature with a big nose and a permanent frown.', colors: [0x7E8C5A, 0xC59A6A],
    cfg: { head: { r: [1.12, .9, .95] }, body: { wb: .8, wt: .6, h: .85 }, arm: { r: .15, len: .4, hand: 'b' }, leg: { len: .18, r: .17, foot: 'b' }, neck: .85,
      face: { eye: 'pupilLid', eyeX: 22, eyeY: 4, brow: 'angry', browY: 14, browS: 1.3, mouth: 'frown', mouthS: 1.2, mouthY: -34, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      b.add(h, b.sph(), 'b', [0, -.12, .92], [.26, .22, .22]);
      [[0, .9, 0], [-.2, .86, -.05], [.2, .86, -.05]].forEach(function (p) { b.spike(h, 'a', .12, .35, p); });
      mirror(function (s) { b.add(h, b.cone(.2, .4), 'a', [s * 1.05, .15, 0], null, [0, 0, -s * 1.3]); });
      b.add(h, b.sph(), 'b', [.5, -.35, .75], .04);
      b.add(h, b.sph(), 'b', [-.55, -.25, .75], .035);
      b.add(B, b.sph(), 'b', [0, .4, front(f, .47) * .7], [.4, .34, .18]);
      [[.35, .62, -.6, .3], [-.5, .3, -.7, .26], [.2, .85, -.5, .2]].forEach(function (q) { b.add(B, b.sph(), 0x5C6E3E, [q[0], q[1], q[2]], [q[3], q[3] * .5, q[3] * .6]); });
    } },

  { id: 'butler', name: 'Tin Butler', mood: 'funny', note: 'An old tin robot in a bowler hat and bow tie, with a monocle and moustache.', colors: [0xB8BEC8, 0xC23B3B],
    cfg: { head: { shape: 'super', e: .5, r: [.8, .85, .78] }, body: { shape: 'super', e: .55, wb: .62, h: 1.05, d: .75, col: 'k' },
      arm: { r: .1, hand: 'w' }, leg: { r: .12, foot: 'k' }, pose: { armL: .35, armR: .35 }, neck: 1.05,
      face: { eye: 'dot', eyeS: .85, eyeX: 20, eyeY: 6, mouth: 'vent', mouthY: -24, blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      var m = new T.Group(); b.add(m, b.torus(.13, .022), 0xD9B04A); b.place(h, [f.headMesh], m, 20, 6, .03);
      b.add(h, b.cap(.008, .4), 0xD9B04A, [.3, -.25, .72]);
      mirror(function (s) {
        b.add(h, b.cap(.05, .22), 'k', [s * .14, -.12, .8], null, [0, 0, s * (PI / 2 - .35)]);
        b.add(h, b.sph(), 'k', [s * .27, -.08, .79], .05);
        b.add(B, b.cone(.11, .16), 'b', [s * .09, .86, .47], null, [0, 0, s * PI / 2]);
        [-.2, 0, .2].forEach(function (y) { b.add(h, b.sph(), 'g', [s * .79, y, .3], .025); });
      });
      b.add(B, b.sph(), 'b', [0, .86, .48], .05);
      b.add(B, b.sup(.5), 'w', [0, .6, .44], [.2, .3, .06]);
      b.add(B, b.cyl(.035, .3), 'b', [0, .6, -.5], null, [PI / 2, 0, 0]);
      b.add(B, b.torus(.13, .04), 'b', [0, .6, -.68]);
      b.add(B, b.cap(.03, .26), 'b', [0, .6, -.68], null, [0, 0, PI / 2]);
      b.add(h, b.cyl(.45, .06), 'k', [0, .82, 0]);
      b.add(h, b.hemiUp(), 'k', [0, .85, 0], [.36, .32, .36]);
      b.sheet(B, 'k', 'k', .55, .62, .6, 140, [0, .3, 0]);
    } },

  { id: 'scholar', name: 'Octopus Scholar', mood: 'funny', note: 'A coral octopus in spectacles and a square cap, holding a book.', colors: [0xE57A6E, 0x3F4B7A],
    cfg: { head: { r: [1.05, 1.15, 1.0] }, body: { wb: .55, wt: .45, h: .35 }, arm: { hide: true }, leg: { hide: true, len: 0 }, neck: .15,
      face: { eye: 'pupil', eyeX: 24, eyeY: -18, mouth: 'none', blush: false } },
    extra: function (b, f) {
      var h = f.head, B = f.body;
      for (var i = 0; i < 6; i++) { var th = rad(i * 60 + 30), c = Math.cos(th), s = Math.sin(th), pts;
        if (i === 2) pts = [[c * .5, .1, s * .5], [-.9, -.1, .5], [-1.08, .15, .55], [-1.02, .5, .5]];
        else pts = [[c * .5, .1, s * .5], [c * .85, 0, s * .85], [c * 1.1, -.08, s * 1.1], [c * 1.3, -.1, s * 1.3], [c * 1.45, .05, s * 1.4]];
        b.strand(B, 'a', pts, .15, .045); }
      mirror(function (s) { var g = new T.Group(); b.add(g, b.torus(.2, .025), 'k'); b.place(h, [f.headMesh], g, s * 24, -18, .04); });
      b.add(h, b.cap(.02, .12), 'k', [0, -.33, .97], null, [0, 0, PI / 2]);
      b.place(h, [f.headMesh], b.mouth('tiny', 1.1), 0, -38, .014);
      b.add(h, b.hemiUp(), 'b', [0, .98, 0], [.52, .3, .52]);
      b.add(h, b.sup(.2), 'b', [0, 1.3, 0], [.75, .04, .75], [0, .3, 0]);
      b.add(h, b.sph(), 'a', [0, 1.34, 0], .06);
      b.strand(h, 0xF2C14E, [[0, 1.34, 0], [.5, 1.3, .15], [.62, 1.1, .2], [.62, .9, .22]], .025);
      b.add(h, b.sph(), 0xF2C14E, [.62, .86, .22], .06);
      var bk = new T.Group(); bk.position.set(-1.02, .72, .52); bk.rotation.set(-.2, .6, .25); B.add(bk);
      b.add(bk, b.sup(.4), 'b', null, [.3, .38, .08]);
      b.add(bk, b.sup(.4), 'w', [.03, 0, .04], [.27, .34, .06]);
      b.add(bk, b.cap(.025, .5), 0xF2C14E, [-.26, 0, .08]);
    } }
);
})();
