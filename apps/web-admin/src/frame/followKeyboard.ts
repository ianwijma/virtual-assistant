/** Less than this is not a keyboard: a browser's own bar that slides, or rounding. */
const SMALLEST_KEYBOARD_PX = 40;

function typingIn(): Element | null {
  const focused = document.activeElement;
  return focused?.matches("input, textarea, [contenteditable]")
    ? focused
    : null;
}

/**
 * Keeps the panel above the on-screen keyboard. Chrome and Firefox make the
 * page itself smaller (`interactive-widget=resizes-content` in index.html), so
 * nothing is left to do there. Safari lays the keyboard over the page: the
 * height that is left goes into the variables of screen.css.
 */
export function followKeyboard() {
  const view = window.visualViewport;
  if (!view) return;
  const root = document.documentElement;
  let shownHeight = 0;
  const update = () => {
    // Times the scale, so zooming in with two fingers is not a keyboard.
    const height = Math.round(view.height * view.scale);
    const field = typingIn();
    if (!field || root.clientHeight - height < SMALLEST_KEYBOARD_PX) {
      shownHeight = 0;
      for (const name of ["--screen-h", "--screen-top", "--safe-bottom"]) {
        root.style.removeProperty(name);
      }
      return;
    }
    root.style.setProperty("--screen-h", `${height}px`);
    // Safari may have moved the page up to show the field.
    root.style.setProperty("--screen-top", `${Math.round(view.offsetTop)}px`);
    // The keyboard covers the phone's own bar.
    root.style.setProperty("--safe-bottom", "0px");
    if (shownHeight !== height) {
      shownHeight = height;
      field.scrollIntoView({ block: "nearest" });
    }
  };
  view.addEventListener("resize", update);
  view.addEventListener("scroll", update);
}
