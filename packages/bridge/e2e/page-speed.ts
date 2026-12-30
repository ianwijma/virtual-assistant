import type { Page } from "@playwright/test";
import { test } from "./browser";

/**
 * Puts in the output what of the time is the browser's: how the page of this tab
 * loaded, how long it takes for a frame, and how late it comes to a task of its own.
 */
export async function tellPageSpeed(tab: Page, name: string) {
  const speed = await tab.evaluate(async () => {
    const FRAMES = 10;
    const [load] = performance.getEntriesByType("navigation");
    const paint = performance.getEntriesByName("first-contentful-paint")[0];
    const { responseEnd, domContentLoadedEventEnd, loadEventEnd } =
      load as PerformanceNavigationTiming;
    const average = async (next: (done: () => void) => void) => {
      const start = performance.now();
      for (let at = 0; at < FRAMES; at++) {
        await new Promise<void>((resolve) => next(resolve));
      }
      return Math.round((performance.now() - start) / FRAMES);
    };
    return {
      responseEnd: Math.round(responseEnd),
      domContentLoaded: Math.round(domContentLoadedEventEnd),
      load: Math.round(loadEventEnd),
      firstPaint: paint && Math.round(paint.startTime),
      perTask: await average((done) => setTimeout(done, 0)),
      perFrame: await average((done) => requestAnimationFrame(() => done())),
    };
  });
  const browser = test.info().project.name;
  console.log(`[speed] ${browser} › ${name}, ms: ${JSON.stringify(speed)}`);
}
