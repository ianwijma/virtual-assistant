const themeClass = /(^|\s)(light|dark|compact|accent-[\w-]+)(\s|$)/;

/**
 * The nearest element that sets the scheme, the density or the accent; else
 * the body. What is drawn in it, such as a sheet over the whole window, keeps
 * the look of the place it came from.
 */
export function themeHost(from: HTMLElement | null): HTMLElement {
  for (let at = from?.parentElement; at; at = at.parentElement) {
    if (at === document.documentElement) break;
    if (themeClass.test(at.className)) return at;
  }
  return document.body;
}
