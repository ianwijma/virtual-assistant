// Keeps windows of the Heem client where the client wants them. On Wayland an
// app cannot place its own window, nor keep it on top or off the keyboard.
//
// The client names one of its windows by its title and gives a rule for it. The
// rule holds for the window that shows now and for each later one with that
// title: on Wayland a window that was hidden is a new one when it shows again.
// The build before GNOME 45 is in ../legacy. Keep the two in step.

import Meta from "gi://Meta";
import * as Main from "resource:///org/gnome/shell/ui/main.js";

// The app id of every window of the client. No other window is ever touched.
const APP_ID = "app.heem.client";

// What a rule can hold, with what holds where the client says nothing.
const EMPTY_RULE = {
  // The distance to the top and the right edge of the work area. The window is
  // not placed without it.
  distance_to_top_right: null,
  above: false,
  on_every_workspace: false,
  // False: the keyboard goes back to the window that had it.
  takes_keyboard: true,
  // False: not in the overview or the window switcher (GNOME 49 and later).
  in_window_lists: true,
};

export class WindowKeeper {
  constructor() {
    this._rules = new Map();
    // The windows that may be, or are, one with a rule.
    this._watched = new Map();
    this._lastFocused = global.display.focus_window;
    this._displaySignals = [
      global.display.connect("window-created", (_display, window) =>
        this._watch(window),
      ),
      global.display.connect("notify::focus-window", () =>
        this._onFocusChanged(),
      ),
      global.display.connect("workareas-changed", () => {
        for (const window of this._watched.keys()) this._place(window);
      }),
    ];
    for (const actor of global.get_window_actors())
      this._watch(actor.meta_window);
  }

  destroy() {
    for (const signal of this._displaySignals)
      global.display.disconnect(signal);
    for (const [window, { signals }] of this._watched)
      for (const signal of signals) window.disconnect(signal);
    this._watched.clear();
    this._rules.clear();
    this._lastFocused = null;
  }

  /** Give the window with this title a rule, in place of the one it had. */
  keep(title, rule) {
    this._rules.set(title, { ...EMPTY_RULE, ...rule });
    for (const [window, watched] of this._watched) {
      if (window.get_title() !== title) continue;
      watched.rule = null;
      this._recognise(window);
    }
  }

  // The title and the app id come after the window is made, before it shows.
  _watch(window) {
    if (this._watched.has(window)) return;
    const recognise = () => this._recognise(window);
    this._watched.set(window, {
      rule: null,
      monitor: 0,
      signals: [
        window.connect("notify::title", recognise),
        window.connect("notify::wm-class", recognise),
        window.connect("size-changed", () => this._place(window)),
        // An older GNOME places a window itself just before it shows.
        window.connect("shown", () => {
          this._stack(window);
          this._place(window);
        }),
        window.connect("unmanaged", () => {
          this._watched.delete(window);
          if (this._lastFocused === window) this._lastFocused = null;
        }),
      ],
    });
    recognise();
  }

  _recognise(window) {
    const watched = this._watched.get(window);
    if (!watched || watched.rule || window.get_wm_class() !== APP_ID) return;
    const rule = this._rules.get(window.get_title());
    if (!rule) return;
    watched.rule = rule;
    // The screen with the pointer. The window stays there while it shows.
    watched.monitor = global.display.get_current_monitor();
    const actor = window.get_compositor_private();
    if (actor?.visible) this._stack(window);
    if (rule.on_every_workspace) window.stick();
    // From GNOME 49. A notification never gets the keyboard when it shows.
    if (!rule.takes_keyboard) window.set_type?.(Meta.WindowType.NOTIFICATION);
    if (!rule.in_window_lists) window.hide_from_window_list?.();
    // The page has a movement of its own for what comes.
    if (actor && !rule.takes_keyboard) Main.wm.skipNextEffect(actor);
    this._place(window);
  }

  // Only once it shows: before that it has no place among the windows.
  _stack(window) {
    const rule = this._watched.get(window)?.rule;
    if (!rule) return;
    if (rule.above) window.make_above();
    else window.unmake_above();
  }

  _place(window) {
    const { rule, monitor } = this._watched.get(window) ?? {};
    if (!rule || rule.distance_to_top_right === null) return;
    const frame = window.get_frame_rect();
    // It has no size yet: this comes again when it has.
    if (frame.width === 0) return;
    // The screen may be gone.
    const screen =
      monitor < global.display.get_n_monitors()
        ? monitor
        : global.display.get_primary_monitor();
    const area = window.get_work_area_for_monitor(screen);
    const left = area.x + area.width - frame.width - rule.distance_to_top_right;
    const top = area.y + rule.distance_to_top_right;
    if (frame.x !== left || frame.y !== top) window.move_frame(true, left, top);
  }

  // GNOME gives a new or clicked window the keyboard. It goes back before
  // another key can be read, since both happen in one turn of the main loop.
  _onFocusChanged() {
    const focused = global.display.focus_window;
    if (this._watched.get(focused)?.rule?.takes_keyboard !== false) {
      this._lastFocused = focused;
      return;
    }
    const time = global.display.get_current_time_roundtrip();
    if (this._lastFocused) this._lastFocused.focus(time);
    else global.display.unset_input_focus(time);
  }
}
