/*
  Screens: draws the medium and wide frames of a screen page (and the width boards) from the composed components.
  Nothing here is a component. It only puts the real parts together at true size, the way a client would.

  Use:  <div class="wd" data-w="1280" data-h="800" data-page="ov" data-state="usual" data-modes="light dark"></div>
        then load this file before icons.js and page.js.
  Data: data-w, data-h        the size of the frame, in px
        data-page             ov (Overview) | tl (Timeline)
        data-state            usual | new | empty | waiting | unreachable   (the Timeline has usual | empty | unreachable)
        data-side             full (default) | rail
        data-modes            "light" (default) | "light dark"
        data-cap              the caption under the frame
        data-notif            card | none        the notification card at the top right (default none)
        data-new              chip | plain       how a new row is marked (default chip)
        data-tablet           household: the household tablet's side bar (no pencil, no person) and household items only
        data-four             override of the four (a list of "icon:Name", separated by commas)
        data-selected         the chosen item of the side bar (default: the page's own)
  Also: window.Screens.frame(options), the same with an object, for a board.
*/
(function () {
  var S = window.Screens = {};

  function item(icon, label, sel) {
    return '<a class="row tap sb-item' + (sel ? ' is-selected' : '') + '"><span class="sb-ic"><i data-i="' + icon + '"></i></span><span class="row-main"><span class="row-title">' + label + '</span></span></a>';
  }
  var FOUR = [['home', 'Overview'], ['assistant', 'Juno'], ['timeline', 'Timeline'], ['chat', 'Chat']];
  var REST = [['lists', 'Lists'], ['clip', 'Clipboard'], ['timer', 'Timers'], ['gear', 'Settings']];

  // The decided side bar (composed/side-bar.html), in its full and rail forms.
  S.sideBar = function (o) {
    var rail = o.side === 'rail';
    var four = o.four || FOUR, rest = o.rest || REST;
    var html = function (list) { return list.map(function (a) { return item(a[0], a[1], a[1] === o.selected); }).join(''); };
    var search = rail
      ? '<div class="sidebar-search"><span class="btn btn-quiet btn-icon rail-search" title="Search"><i data-i="magnifying-glass"></i></span></div>'
      : '<div class="sidebar-search"><div class="field field-search"><i data-i="magnifying-glass" data-s="14"></i><span class="field-text"><span class="ph">Search areas</span></span></div></div>';
    var pencil = o.tablet ? '' : '<span class="btn btn-quiet btn-icon btn-sm" title="Change the four"><i data-i="pencil-simple"></i></span>';
    var foot = o.tablet ? '' : '<div class="sidebar-foot"><span class="sb-person" role="button" tabindex="0"><span class="who"><span class="avatar accent-tide">A</span><div><span class="t-label">Alex</span></div></span></span></div>';
    return '<aside class="sidebar glass' + (rail ? ' is-rail' : '') + '">' + search +
      '<div class="sidebar-body"><div class="sidebar-group"><div class="sidebar-lab"><div class="label">Your four</div>' + pencil + '</div><div class="list inset">' + html(four) + '</div></div>' +
      '<hr class="divider sidebar-line"><div class="sidebar-group"><div class="label">All areas</div><div class="list inset">' + html(rest) + '</div></div></div>' + foot + '</aside>';
  };

  function row(icon, title, sub, end, cls) {
    return '<div class="row row-float card card-plain tap' + (cls ? ' ' + cls : '') + '"><i data-i="' + icon + '"></i><span class="row-main"><span class="row-title">' + title + '</span><span class="row-sub">' + sub + '</span></span>' + (end ? '<span class="row-end">' + end + '</span>' : '') + '</div>';
  }
  function waitRow(icon, title, cls) {
    return '<div class="row row-float card card-plain tap is-waiting' + (cls ? ' ' + cls : '') + '"><i data-i="' + icon + '"></i><span class="row-main"><span class="row-title">' + title + '</span><span class="row-sub card-wait"><i data-i="cloudoff"></i>Waiting to send</span></span></div>';
  }
  var stop = '<span class="btn btn-sm btn-primary">Stop</span>';
  var time = function (t) { return '<span class="row-time">' + t + '</span>'; };
  var snoozed = '<div class="row row-float card card-plain tap is-dimmed"><i data-i="alarm"></i><span class="row-main"><span class="row-title">Bins go out tonight</span><span class="row-sub nl-snz"><i data-i="alarm"></i><span>Reminder snoozed until 8:00</span></span></span></div>';
  var sam = '<div class="row row-float card card-plain tap"><i data-i="sparkle"></i><span class="row-main"><span class="row-title">Send this to Sam?</span><span class="row-sub">Juno asks</span></span><span class="row-end"><span class="btn btn-sm btn-primary">Yes</span><span class="btn btn-sm">No</span></span></div>';

  // The Overview list: the Talk card, then the three sections.
  function overview(o) {
    var st = o.state, unreach = st === 'unreachable';
    var talk = '<div class="list float"><div class="row row-float card card-plain tap"><span class="figure card-fig"><span class="character"></span></span><span class="row-main"><span class="row-title">Talk to Juno</span><span class="row-sub">' +
      (unreach ? 'Cannot reach home right now' : 'Tap or say “Hey Juno”') + '</span></span></div></div>';
    if (st === 'empty') {
      return '<div class="nl is-fill">' + talk + '<div class="nl-quiet"><div class="empty-line" style="padding:0;max-width:34ch">You are all caught up, and nothing is running.</div></div></div>';
    }
    if (o.tablet) {
      return '<div class="nl">' + talk +
        '<div class="nl-sec"><div class="label"><span class="dot warning"></span>Needs attention</div><div class="list float">' +
          row('sparkle', 'Add oat milk to Shopping?', 'Juno asks', '<span class="btn btn-sm btn-primary">Add</span><span class="btn btn-sm">No</span>') +
          row('timer', 'Kitchen timer done', 'Kitchen · now', stop) + '</div></div>' +
        '<div class="nl-sec"><div class="label">Being worked on</div><div class="list float">' +
          row('lists', 'Shopping', '2 left of 3') + row('timer', 'Oven timer', '12:30 left', '<span class="btn btn-sm">Pause</span>') + '</div></div></div>';
    }
    var newRow = '';
    if (st === 'new') {
      newRow = o.newMark === 'plain'
        ? row('timer', 'Egg timer done', 'Kitchen · now', stop)
        : row('timer', 'Egg timer done', 'Kitchen · now', '<span class="chip accent">New</span>' + stop, 'is-new');
    }
    var pasta = row('timer', 'Pasta timer', '07:42 left', '<span class="btn btn-sm">Pause</span>');
    var shopping = unreach ? waitRow('lists', 'Shopping') : row('lists', 'Shopping', '2 left of 3');
    return '<div class="nl">' + talk +
      '<div class="nl-sec"><div class="label"><span class="dot warning"></span>Needs attention</div><div class="list float">' + newRow + sam + row('bell', 'Parcel arrives tomorrow', 'Email · 2 min ago') + '</div></div>' +
      '<div class="nl-sec"><div class="label">Being worked on</div><div class="list float">' + pasta + shopping + snoozed + '</div></div>' +
      '<div class="nl-sec"><div class="label">Settled</div><div class="label day">Today</div><div class="list float">' +
        row('timer', 'Kettle timer', 'Done at 7:50', time('7:50'), 'is-dimmed') + row('mail', 'Dinner on Sunday', 'Email from Mia', time('7:12'), 'is-dimmed') + '</div>' +
        '<div class="label day">Yesterday</div><div class="list float">' + row('bell', 'Water the plants', 'Reminder, 17:00', time('17:01'), 'is-dimmed') + '</div></div></div>';
  }

  // The Timeline stream.
  function timeline(o) {
    var item = function (t, cls, icon, title, sub, end, dim) {
      return '<div class="tl-item ' + cls + '"><span class="tl-t">' + t + '</span><span class="tl-rail"><span class="tl-dot"></span></span>' +
        '<div class="row row-float card-plain card tap' + (dim ? ' is-dimmed' : '') + '"><i data-i="' + icon + '"></i><span class="row-main"><span class="row-title">' + title + '</span><span class="row-sub">' + sub + '</span></span>' + (end || '') + '</div></div>';
    };
    var waitItem = function (t, cls, icon, title) {
      return '<div class="tl-item ' + cls + '"><span class="tl-t">' + t + '</span><span class="tl-rail"><span class="tl-dot"></span></span>' +
        '<div class="row row-float card-plain card tap is-waiting is-dimmed"><i data-i="' + icon + '"></i><span class="row-main"><span class="row-title">' + title + '</span><span class="row-sub card-wait"><i data-i="cloudoff"></i>Waiting to send</span></span></div></div>';
    };
    var day = function (name, first) { return '<div class="tl-day' + (first ? ' is-first' : '') + '"><span></span><span class="tl-rail"></span><div class="label day">' + name + '</div></div>'; };
    var now = function (card) {
      return '<div class="tl-now' + (card ? ' has-card' : '') + '"><span class="tl-t">Now</span><span class="tl-rail"><span class="tl-dot"></span></span>' +
        (card ? '<div class="row row-float card-plain card tap"><i data-i="timer"></i><span class="row-main"><span class="row-title">Pasta</span><span class="row-sub">Ends at 18:40</span></span><span class="row-end"><span class="btn btn-sm">Pause</span></span></div>' : '<span class="tl-now-line"></span>') + '</div>';
    };
    if (o.state === 'empty') {
      return '<div class="tl">' + now(false) + '<div class="tl-empty-row"><span></span><span class="tl-rail"></span><p class="empty-line">Nothing has happened today, and nothing is coming.</p></div></div>';
    }
    var unreach = o.state === 'unreachable';
    var h = o.tablet;
    return '<div class="tl">' + day('Tomorrow', true) + item('8:00', 'is-soon is-first', 'bell', 'Bin day', 'Reminder') +
      day('Today') + item('19:30', 'is-soon', 'bell', 'Bins go out tonight', 'Reminder') + now(true) +
      (unreach ? waitItem('18:12', 'is-past', 'lists', 'Shopping list') : (h ? '' : item('18:12', 'is-past', 'assistant', 'Call with Juno', '4 minutes', '', true))) +
      (h ? '' : item('8:10', 'is-past', 'mail', 'Parcel arrives tomorrow', 'Email from Jo', '', true)) +
      item('7:54', 'is-past', 'lists', 'Sam added milk', 'Shopping list', '', true) + day('Yesterday') +
      item('18:52', 'is-past', 'timer', 'Pasta', 'Ran for 8 minutes', '', true) +
      (h ? '' : item('13:05', 'is-past', 'mail', 'Dinner on Sunday', 'Email from Mia', '', true)) +
      day('Friday 27 November') + item('17:01', 'is-past is-last', 'bell', 'Water the plants', 'Reminder', '', true) + '</div>';
  }

  function head(o) {
    var ov = o.page !== 'tl';
    var icon = ov ? 'home' : 'timeline', title = ov ? 'Overview' : 'Timeline';
    var sentence = ov ? 'Questions, reminders and what is running.' : 'What happened today, and what is coming.';
    var chips = '';
    if (ov && o.state !== 'empty') chips += '<span class="chip accent">' + (o.state === 'new' ? '3' : '2') + ' need you</span>';
    if (o.state === 'unreachable' && !o.tablet) chips += '<span class="chip accent top-count pghead-wait"><i data-i="cloudoff" class="sm"></i>1 change waiting</span>';
    return '<div class="pghead"><span class="icon-box l"><i data-i="' + icon + '"></i></span><div class="pghead-main"><div class="pghead-row"><h2 class="pghead-t">' + title + '</h2>' + chips + '</div><p class="pghead-s">' + sentence + '</p></div></div>';
  }

  // The top of the page column: the wait line or the banner (quiet-states.html: "a wide page column").
  function topWide(o) {
    if (o.state === 'waiting') return '<div class="top-wide"><div class="wait-line is-still"></div></div>';
    if (o.state === 'unreachable') return '<div class="top-wide"><div class="banner banner-warn"><span class="grow">Home cannot be reached. Showing the copy from 14:02.</span><span class="btn btn-sm">Try again</span></div></div>';
    return '';
  }

  var notif = '<div class="wf-notif"><div class="glass ncard"><div class="ncard-hd"><i data-i="timer"></i><span class="t-strong grow ell">Egg timer</span><span class="row-time">now</span></div><span class="ncard-text">Six minutes are up.</span></div></div>';

  // o: w, h, mode, page, state, side, notif, newMark, tablet, four, selected
  S.frame = function (o) {
    o = o || {};
    var ov = o.page !== 'tl';
    o.state = o.state || 'usual';
    var sel = o.selected || (ov ? 'Overview' : 'Timeline');
    var body = ov ? overview(o) : timeline(o);
    var side = S.sideBar({ side: o.side, four: o.four, rest: o.rest, tablet: o.tablet, selected: sel });
    return '<div class="wf stage backdrop roomy ' + (o.mode || 'light') + '" style="width:' + o.w + 'px;height:' + (o.h || 800) + 'px">' + side +
      '<div class="surface nl-page">' + topWide(o) + head(o) + '<div class="nl-body">' + body + '</div>' + (o.notif === 'card' ? notif : '') + '</div></div>';
  };

  function parseList(s) {
    return s.split(',').map(function (x) { var p = x.split(':'); return [p[0].trim(), p[1].trim()]; });
  }

  S.mount = function () {
    [].slice.call(document.querySelectorAll('.wd')).forEach(function (d) {
      var ds = d.dataset;
      var modes = (ds.modes || 'light').split(' ');
      var cells = modes.map(function (m) {
        var cap = [ds.w + ' by ' + (ds.h || 800), m, ds.cap].filter(Boolean).join(' · ');
        var f = S.frame({
          w: +ds.w, h: +(ds.h || 800), mode: m, page: ds.page, state: ds.state, side: ds.side,
          notif: ds.notif, newMark: ds.new, tablet: !!ds.tablet,
          four: ds.four ? parseList(ds.four) : null, rest: ds.rest ? parseList(ds.rest) : null, selected: ds.selected
        });
        return '<div class="wd-cell"><span class="wd-cap">' + cap + '</span>' + f + '</div>';
      }).join('');
      d.className = 'wd-scroll';
      d.innerHTML = '<div class="wd-pair">' + cells + '</div>';
    });
  };
  S.mount();

  // A Timeline opens at Now: where the stream overflows, the Now mark sits near the top third.
  S.scrollToNow = function () {
    [].slice.call(document.querySelectorAll('.sp-body, .wf .nl-body, .fr:not(.crop) .nl-body')).forEach(function (c) {
      var now = c.querySelector('.tl-now');
      if (!now) return;
      var cr = c.getBoundingClientRect(), nr = now.getBoundingClientRect();
      if (c.scrollHeight <= c.clientHeight) return;
      c.scrollTop += nr.top - cr.top - c.clientHeight / 3;
    });
  };
  window.addEventListener('load', S.scrollToNow);
})();
