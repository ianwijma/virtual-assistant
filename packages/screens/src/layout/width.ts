import { useEffect, useState } from "react";

/**
 * The three layouts by width: below 600 a phone (one column, the tab bar),
 * 600 to 899 the side bar as a rail, 900 and up the full side bar.
 */
export type WidthClass = "narrow" | "rail" | "wide";

export const railFrom = 600;
export const wideFrom = 900;

export function widthClass(widthInPixels: number): WidthClass {
  if (widthInPixels < railFrom) return "narrow";
  if (widthInPixels < wideFrom) return "rail";
  return "wide";
}

/** The width class of the window, kept up to date while it is resized. */
export function useWidthClass(): WidthClass {
  const [current, setCurrent] = useState<WidthClass>(() =>
    widthClass(window.innerWidth),
  );
  useEffect(() => {
    const update = () => setCurrent(widthClass(window.innerWidth));
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return current;
}
