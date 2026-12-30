import type { Bridge, GlanceBar } from "@heem/bridge";

type Listener = (bars: GlanceBar[]) => void;
type GlanceBarStore = {
  /** Undefined until home has sent them in this run of the page. */
  latest: GlanceBar[] | undefined;
  listeners: Set<Listener>;
};

const stores = new WeakMap<Bridge, GlanceBarStore>();

/**
 * Keep the glance bars that home sent last, for the whole run of the page. Home
 * sends them only when they change, and may do so before the idle screen is
 * there. Call it where the bridge is opened.
 */
export function watchGlanceBars(bridge: Bridge): GlanceBarStore {
  const known = stores.get(bridge);
  if (known) return known;
  const store: GlanceBarStore = { latest: undefined, listeners: new Set() };
  stores.set(bridge, store);
  bridge.on("glance.bars", ({ bars }) => {
    store.latest = bars;
    for (const listener of store.listeners) listener(bars);
  });
  return store;
}
