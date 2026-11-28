/*
  Builds an example page. It is not part of any component.

  Icons:  <i data-i="bell"></i> becomes the Phosphor icon of that name from
          icons.js, at the size of the --icon token. data-s="14" gives a size
          in pixels, class="sm" the small size.

  Demos:  <div class="demo"> ... </div> is shown twice, in light and in dark.
          data-ground   glass (default) | thick | plain | bare
          data-accent   tide | ember | aurora | moss | blossom | cherry | graphite
          data-density  roomy | compact
          data-modes    "light dark" (default) | light | dark
          data-wall     backdrop (default) | wallpaper
          data-fallback no-blur | solid
          data-cap      extra words for the caption of the stage

  The switches at the top change the accent and the density of every stage
  that does not set its own. ?mode=light or ?mode=dark in the address shows
  one mode only, full width.
*/
(function () {
  var ACCENTS = ['tide', 'ember', 'blossom', 'cherry', 'aurora', 'moss', 'graphite'];
  var only = (location.search.match(/mode=(light|dark)/) || [])[1];

  function svg(name, size, cls) {
    var style = size ? ' style="width:' + size + 'px;height:' + size + 'px"' : '';
    return '<svg class="ic' + (cls ? ' ' + cls : '') + '"' + style + ' viewBox="0 0 256 256" fill="currentColor" aria-hidden="true">' +
      ((window.ICONS || {})[name] || '') + '</svg>';
  }
  window.icon = svg;

  var grounds = {
    glass: '<div class="glass demo-card">', thick: '<div class="glass-thick demo-card">',
    plain: '<div class="surface demo-card">', bare: '<div class="demo-bare">'
  };
  var groundName = { glass: 'on glass', thick: 'on thick glass', plain: 'on a plain surface', bare: 'on the backdrop' };

  [].slice.call(document.querySelectorAll('.demo')).forEach(function (d) {
    var g = d.dataset.ground || 'glass';
    var modes = only ? [only] : (d.dataset.modes || 'light dark').split(' ');
    var cls = ['stage', d.dataset.wall || 'backdrop'];
    if (d.dataset.accent) cls.push('accent-' + d.dataset.accent, 'own-accent');
    if (d.dataset.density) cls.push(d.dataset.density, 'own-density');
    if (d.dataset.fallback) cls.push(d.dataset.fallback);
    var pair = document.createElement('div');
    pair.className = 'pair' + (modes.length === 1 ? ' one' : '');
    pair.innerHTML = modes.map(function (m) {
      var cap = [m, groundName[g], d.dataset.density, d.dataset.fallback, d.dataset.cap].filter(Boolean).join(' · ');
      return '<div class="' + cls.join(' ') + ' ' + m + '"><span class="stage-cap">' + cap + '</span>' + grounds[g] + d.innerHTML + '</div></div>';
    }).join('');
    d.replaceWith(pair);
  });

  [].slice.call(document.querySelectorAll('i[data-i]')).forEach(function (e) {
    e.outerHTML = svg(e.getAttribute('data-i'), e.getAttribute('data-s'), e.className);
  });

  var tools = document.querySelector('.page-tools');
  if (!tools) return;
  var state = { accent: 'tide', density: 'roomy' };
  function apply() {
    [].slice.call(document.querySelectorAll('.stage')).forEach(function (s) {
      if (!s.classList.contains('own-accent')) {
        ACCENTS.forEach(function (a) { s.classList.remove('accent-' + a); });
        s.classList.add('accent-' + state.accent);
      }
      if (!s.classList.contains('own-density')) {
        s.classList.toggle('compact', state.density === 'compact');
      }
    });
    [].slice.call(tools.querySelectorAll('button')).forEach(function (b) {
      b.classList.toggle('on', state[b.dataset.k] === b.dataset.v);
    });
  }
  tools.innerHTML =
    '<span class="set">Accent ' + ACCENTS.map(function (a) {
      return '<button class="dot accent-' + a + '" data-k="accent" data-v="' + a + '" title="' + a + '"></button>';
    }).join('') + '</span>' +
    '<span class="set">Density <button data-k="density" data-v="roomy">Roomy</button><button data-k="density" data-v="compact">Compact</button></span>';
  tools.addEventListener('click', function (e) {
    var b = e.target.closest('button'); if (!b) return;
    state[b.dataset.k] = b.dataset.v; apply();
  });
  var q = location.search;
  var a = (q.match(/accent=(\w+)/) || [])[1]; if (a) state.accent = a;
  var dn = (q.match(/density=(\w+)/) || [])[1]; if (dn) state.density = dn;
  apply();
})();
