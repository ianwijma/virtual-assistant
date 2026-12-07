/** One open layer in the stack: where focus goes back to when it goes. */
export type FocusLayer<Target> = { opener: Target | null };

/**
 * Takes a layer out of the stack of open layers, the newest last. Only the
 * newest layer owns focus, so only its going gives back an opener to focus.
 * A layer lower down that goes first focuses nothing: it hands its opener to
 * the layer just above it, when that layer's own opener was inside it (and so
 * goes with it), or when that layer had none.
 */
export function removeFocusLayer<Target>(
  stack: FocusLayer<Target>[],
  layer: FocusLayer<Target>,
  isInside: (target: Target) => boolean,
): Target | null {
  const at = stack.indexOf(layer);
  if (at === -1) return null;
  stack.splice(at, 1);
  if (at === stack.length) return layer.opener;
  const above = stack[at];
  if (above && (above.opener === null || isInside(above.opener))) {
    above.opener = layer.opener;
  }
  return null;
}
