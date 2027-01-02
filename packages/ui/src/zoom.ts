/**
 * Stops zooming with two fingers in Safari, which does not listen to the
 * `user-scalable=no` of the page's viewport. Only Safari sends this event. The
 * `touch-action` in styles.css asks for the same.
 */
export function stopPinchZoom() {
  document.addEventListener(
    "gesturestart",
    (event) => event.preventDefault(),
    // Safari may take a listener on the document as one that stops nothing.
    { passive: false },
  );
}
