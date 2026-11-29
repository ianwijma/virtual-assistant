/*
  Plays a scripted interaction on a motion page, over and over, so that it
  can be watched and recorded. It is not part of any component.

  A page calls Film.play(async function (f) { ... }) with a script made of:
    await f.say('What happens', 'fast · spring')   the caption under the stage, and the tokens at work
    await f.move(el)            the pointer travels to the middle of el (or to [x, y] inside el: f.move(el, .8, .5))
    await f.press(el)           the pointer presses: el gets is-pressed for the hold, then loses it
    await f.hover(el, on)       el gets or loses is-hover
    await f.wait(ms)
    await f.type(el, 'words')   writes the words into el, one letter at a time
    f.on(el, 'is-on')  f.off(el, 'is-on')  f.toggle(el, 'is-on')
    f.touch() / f.mouse()       the look of the pointer: a finger's dot or an arrow
    f.hide() / f.show()         the pointer
  The script runs, the page's reset() is called if it has one, and it runs again.
  ?reduced in the address plays it with reduced motion. ?once stops after one run
  and sets window.filmDone, which the recorder waits for.
*/
(function () {
  var q = location.search;
  if (/reduced/.test(q)) document.documentElement.classList.add('reduced-motion');
  var once = /once/.test(q);
  var ptr = document.createElement('div'); ptr.className = 'film-ptr touch';
  var cap = null, tok = null, x = 80, y = 80;
  function sleep(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }
  function el(e) { return typeof e === 'string' ? document.querySelector(e) : e; }
  function place() { ptr.style.transform = 'translate(' + x + 'px,' + y + 'px)'; }
  var f = {
    wait: sleep,
    touch: function () { ptr.className = 'film-ptr touch'; },
    mouse: function () { ptr.className = 'film-ptr mouse'; },
    hide: function () { ptr.classList.add('gone'); },
    show: function () { ptr.classList.remove('gone'); },
    on: function (e, c) { el(e).classList.add(c); },
    off: function (e, c) { el(e).classList.remove(c); },
    toggle: function (e, c) { return el(e).classList.toggle(c); },
    say: async function (text, tokens) {
      if (cap) cap.textContent = text || '';
      if (tok) tok.textContent = tokens || '';
      await sleep(250);
    },
    /* Move to a point inside e: fx and fy run from 0 to 1, the middle by default. */
    move: async function (e, fx, fy, ms) {
      var r = el(e).getBoundingClientRect();
      var nx = r.left + r.width * (fx == null ? .5 : fx), ny = r.top + r.height * (fy == null ? .5 : fy);
      var d = Math.hypot(nx - x, ny - y); ms = ms || Math.max(260, Math.min(700, d * 1.6));
      ptr.style.transition = 'transform ' + ms + 'ms cubic-bezier(.4,0,.2,1), opacity 200ms';
      x = nx; y = ny; place(); await sleep(ms + 60);
    },
    /* Follow the pointer along a straight drag inside e, calling step(fraction) as it goes. */
    drag: async function (e, from, to, ms, step) {
      var r = el(e).getBoundingClientRect(); ms = ms || 900;
      ptr.classList.add('down'); ptr.style.transition = 'opacity 200ms';
      var t0 = performance.now();
      await new Promise(function (done) {
        (function tick(now) {
          var k = Math.min(1, (now - t0) / ms), ease = k < .5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2;
          var v = from + (to - from) * ease;
          x = r.left + r.width * v; place(); if (step) step(v);
          if (k < 1) requestAnimationFrame(tick); else done();
        })(t0);
      });
      ptr.classList.remove('down');
    },
    hover: function (e, on) { el(e).classList.toggle('is-hover', on !== false); },
    press: async function (e, hold) {
      e = el(e); ptr.classList.add('down'); e.classList.add('is-pressed');
      await sleep(hold || 150);
      ptr.classList.remove('down'); e.classList.remove('is-pressed');
    },
    type: async function (e, text, per) {
      e = el(e);
      for (var i = 0; i < text.length; i++) { e.textContent += text[i]; await sleep(per || 70); }
    },
    play: async function (script) {
      document.body.appendChild(ptr); place();
      cap = document.querySelector('.film-cap'); tok = document.querySelector('.film-tok');
      await sleep(600);
      for (;;) {
        await script(f);
        if (once) { window.filmDone = true; return; }
        await sleep(900);
        if (window.reset) window.reset();
      }
    }
  };
  window.Film = f;
})();
