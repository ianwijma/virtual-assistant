import type { Page } from "@playwright/test";
import { test } from "./browser";

type PageMoment = {
  at: number;
  /** Somebody touched this. */
  touched?: string;
  /** The heading of a screen that is new. */
  screen?: string;
  /** For so long, from then on, the page came to nothing else. */
  busyFor?: number;
};

declare global {
  interface Window {
    pageMoments?: PageMoment[];
  }
}

/**
 * Does the work on this tab, and puts in the output when the page was touched,
 * showed another screen or was busy, in ms since it was loaded. Long steps
 * without a busy page are those of the test or the browser, not of the page.
 */
export async function tellPageMoments<T>(
  tab: Page,
  name: string,
  work: () => Promise<T>,
): Promise<T> {
  await tab.evaluate(() => {
    const BUSY_FROM_MS = 100;
    const moments: PageMoment[] = [];
    window.pageMoments = moments;
    const now = () => Math.round(performance.now());
    let last = now();
    setInterval(() => {
      const busyFor = now() - last;
      if (busyFor > BUSY_FROM_MS) moments.push({ at: last, busyFor });
      last = now();
    }, 10);
    window.addEventListener(
      "pointerdown",
      ({ target }) => {
        const touched = (target as Element).textContent?.slice(0, 20) ?? "";
        moments.push({ at: now(), touched });
      },
      true,
    );
    const headingNow = () =>
      document.querySelector("h1, h2")?.textContent ?? "none";
    let heading = headingNow();
    new MutationObserver(() => {
      if (headingNow() === heading) return;
      heading = headingNow();
      moments.push({ at: now(), screen: heading });
    }).observe(document.body, {
      childList: true,
      subtree: true,
      characterData: true,
    });
  });
  const result = await work();
  const moments = await tab.evaluate(() => window.pageMoments);
  const browser = test.info().project.name;
  console.log(`[moments] ${browser} › ${name}: ${JSON.stringify(moments)}`);
  return result;
}
