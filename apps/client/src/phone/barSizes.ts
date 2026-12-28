declare global {
  interface Window {
    /** Added by the Android shell (MainActivity). Absent in a browser. */
    HeemBars?: {
      /** Top, right, bottom and left in CSS pixels. Empty when not known yet. */
      sizes(): string;
    };
  }
}

const sides = ["top", "right", "bottom", "left"];

/**
 * Take the sizes of Android's system bars when the page starts. The shell sets
 * each later change itself, but what it sets while the page loads is lost.
 */
export function readBarSizes() {
  const sizes = window.HeemBars?.sizes().split(" ") ?? [];
  if (sizes.length !== sides.length) return;
  sides.forEach((side, index) => {
    document.documentElement.style.setProperty(
      `--android-inset-${side}`,
      `${sizes[index]}px`,
    );
  });
}
