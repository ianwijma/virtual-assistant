// Plays the alarm, and knows whether the browser lets it. What a browser says
// about that is not relied on: only a clock that moves is sound.
import { TOUCHES } from "../touches";
import type { RingSpeaker } from "./ringSpeaker";

/** How often it is looked at whether the clock moves. */
export const LOOK_EVERY_MS = 100;

/** A clock that stands still for this long makes no sound. */
export const STILL_MS = 1000;

/**
 * The browser paused a page that did not look for this long. Out of view it looks
 * once a second at most.
 */
export const PAUSED_MS = 3000;

/** The same while nothing is heard, which can last for hours. */
export const LOOK_SLOWLY_MS = 1000;

/** How often the browser is asked again to play what has to ring. */
export const TRY_AGAIN_MS = 5000;

/** How long after an alarm that could not be fetched it is fetched again. */
export const LOAD_AGAIN_MS = 5000;

/** On the buttons that end a ring: a touch on them must not let it be heard. */
export const RING_ANSWER = "data-ring-answer";

/** No leave to play by itself in every browser, but it comes before the others. */
const TOUCH_BEGINS = "pointerdown";

export type RingPlayer = ReturnType<typeof createRingPlayer>;

export function createRingPlayer({
  openSpeaker,
  page,
  place,
}: {
  /** Throws when this browser has no sound. */
  openSpeaker: (onChange: () => void) => RingSpeaker;
  page: Document;
  /** Only the tab that surely has the web app may start to sound. */
  place: {
    /** Known at once. Never while the page is out of view. */
    isSure(): boolean;
    /** Asked of the browser, for a page out of view (decision 2771). */
    has(): Promise<boolean>;
    subscribe(listener: () => void): () => void;
  };
}) {
  const listeners = new Set<() => void>();
  let isClosed = false;
  let speaker: RingSpeaker | undefined;
  let isLoaded = false;
  /** Not known until the first try is over. */
  let isAllowed: boolean | undefined;
  /** Something has to ring. */
  let isWanted = false;
  let isAlarmOn = false;
  let isHeard = false;
  /** Runs during a try and while it rings. */
  let watch: ReturnType<typeof setInterval> | undefined;
  let watchEveryMs = 0;
  let lastTime = 0;
  let movedAt = 0;
  let lookedAt = 0;
  let openedAt = 0;
  /** When the browser was asked last to play. */
  let askedAt = 0;
  /** Counts the questions about the place. Only the last answer counts. */
  let asks = 0;
  let loadingAgain: ReturnType<typeof setTimeout> | undefined;

  const isInView = () => page.visibilityState === "visible";
  const mayStart = () => isInView() && place.isSure();
  // Out of view it is no promise: the browser may pause the page.
  const canRingNow = () => mayStart() && isAllowed === true && isLoaded;

  let told = "";
  const tell = () => {
    const now = `${canRingNow()} ${isAllowed} ${isHeard}`;
    if (isClosed || now === told) return;
    told = now;
    for (const listener of [...listeners]) listener();
  };

  const lookEvery = (ms: number) => {
    if (watch !== undefined && watchEveryMs === ms) return;
    clearInterval(watch);
    watchEveryMs = ms;
    watch = setInterval(look, ms);
  };

  /** The audio context runs only during a try and while something has to ring. */
  const rest = () => {
    clearInterval(watch);
    watch = undefined;
    speaker?.pause();
  };

  const askToPlay = () => {
    askedAt = Date.now();
    speaker?.resume();
  };

  const silence = () => {
    if (isAlarmOn) speaker?.stopAlarm();
    isAlarmOn = false;
    isHeard = false;
  };

  /**
   * The browser plays nothing. What has to ring stays ready and is tried again now
   * and then: the browser may only be slow, or busy with a phone call. A touch may
   * be needed, so that is said meanwhile.
   */
  const block = () => {
    isHeard = false;
    isAllowed = false;
    if (isWanted) lookEvery(LOOK_SLOWLY_MS);
    tell();
  };

  const look = () => {
    if (!speaker) return;
    const now = Date.now();
    const wasPaused = now - lookedAt >= PAUSED_MS;
    lookedAt = now;
    // Another tab may have taken the place meanwhile. In view the page looks for
    // that itself.
    if (wasPaused && isWanted && !isInView()) {
      movedAt = now;
      // The clock tells right below whether it still is.
      isHeard = false;
      void askAndStart();
    }
    const time = speaker.time();
    const hasMoved = speaker.isRunning() && time > lastTime;
    lastTime = time;
    if (hasMoved) {
      movedAt = now;
      isAllowed = true;
      if (isWanted) {
        isHeard = isAlarmOn;
        lookEvery(LOOK_EVERY_MS);
      } else rest();
      tell();
      return;
    }
    tell();
    if (now - movedAt < STILL_MS) return;
    block();
    const isLongAgo = now - askedAt >= TRY_AGAIN_MS;
    // Without anything to ring one try is enough.
    if (!isWanted && isLongAgo) rest();
    else if (isWanted && isLongAgo) askAgain();
  };

  /** Not at a touch: most often the browser then plays only after an interruption. */
  const askAgain = () => {
    if (mayStart()) askToPlay();
    else if (!isInView()) void askAndStart();
  };

  /** The browser may stop it, or say that it goes on. */
  const onSpeakerChange = () => {
    if (!speaker) return;
    if (isHeard ? !speaker.isRunning() : speaker.isInterrupted()) block();
    else if (isWanted && !isHeard && watch !== undefined) {
      if (speaker.isRunning()) lookEvery(LOOK_EVERY_MS);
      // An interruption ended. Not at once again, for a browser that says no.
      else if (Date.now() - askedAt >= STILL_MS) askAgain();
    }
  };

  const startAlarm = () => {
    if (!isWanted || !isLoaded || isAlarmOn) return;
    speaker?.startAlarm();
    isAlarmOn = true;
  };

  const load = async () => {
    clearTimeout(loadingAgain);
    if (isLoaded || !speaker) return;
    try {
      await speaker.load();
      if (isClosed) return;
      isLoaded = true;
      // The page may have gone out of view meanwhile: then the place is asked for.
      if (mayStart() && watch !== undefined) startAlarm();
      else tryNow();
      tell();
    } catch (error) {
      console.warn("web app: the alarm could not be loaded", error);
      if (!isClosed) loadingAgain = setTimeout(load, LOAD_AGAIN_MS);
    }
  };

  /** Try to play: without a sound when nothing has to ring. */
  const tryNow = (isTouched = false) => {
    if (isClosed || (isWanted ? isHeard : isAllowed)) return;
    if (mayStart()) start(isTouched);
    else if (isWanted && !isInView()) void askAndStart();
  };

  /** Out of view: ring only once the browser says that this tab has the place. */
  const askAndStart = async () => {
    const thisAsk = ++asks;
    const hasPlace = await place.has();
    if (thisAsk !== asks || isClosed || !isWanted || isInView()) return;
    if (!hasPlace) {
      silence();
      rest();
      tell();
    } else if (!isHeard) start();
  };

  const start = (isTouched = false) => {
    // Safari can leave one that was interrupted silent for good. A touch comes as
    // more than one event: the next one does not end what the first one began.
    const isOld = Date.now() - openedAt >= STILL_MS;
    if (isTouched && isAllowed === false && isOld) {
      silence();
      speaker?.close();
      speaker = undefined;
    }
    try {
      if (!speaker) {
        speaker = openSpeaker(onSpeakerChange);
        openedAt = Date.now();
      }
    } catch (error) {
      console.warn("web app: this browser cannot ring", error);
      isAllowed = false;
      tell();
      return;
    }
    void load();
    startAlarm();
    lastTime = speaker.time();
    movedAt = Date.now();
    lookedAt = movedAt;
    askToPlay();
    lookEvery(LOOK_EVERY_MS);
  };

  const onTouch = (event: Event) => {
    const { target, type } = event;
    const isOnAnswer =
      target instanceof Element && target.closest(`[${RING_ANSWER}]`);
    // Of the keys on such a button only these two press it.
    const isOtherKey =
      event instanceof KeyboardEvent && ![" ", "Enter"].includes(event.key);
    if (isOnAnswer && !isOtherKey) {
      // A browser may let what waits for a touch play by this one.
      if (isWanted && !isHeard && speaker) {
        speaker.pause();
        askedAt = Date.now();
      }
    } else if (type !== TOUCH_BEGINS) tryNow(true);
  };
  const touches = [TOUCH_BEGINS, ...TOUCHES];
  for (const touch of touches) page.addEventListener(touch, onTouch, true);

  /** The page went out of view or came back, or its place became sure or unsure. */
  const onPlace = () => {
    tryNow();
    tell();
  };
  page.addEventListener("visibilitychange", onPlace);
  const stopPlace = place.subscribe(onPlace);
  tryNow();

  return {
    /** Whether an alarm that is due at this moment would be heard. */
    canRingNow,
    /** The browser wants a touch first, or plays nothing at all. */
    isBlocked: () => isAllowed === false,
    /** The alarm is really heard. */
    isHeard: () => isHeard,
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Ring until `stop`, from when the browser and the place let it. */
    start() {
      if (isWanted || isClosed) return;
      isWanted = true;
      tryNow();
    },
    stop() {
      if (!isWanted) return;
      isWanted = false;
      silence();
      // A try that is not over goes on, without a sound.
      if (isAllowed) rest();
      tell();
    },
    /** Call it at a touch. */
    tryAtTouch: () => tryNow(true),
    close() {
      isClosed = true;
      isWanted = false;
      silence();
      clearInterval(watch);
      clearTimeout(loadingAgain);
      speaker?.close();
      stopPlace();
      page.removeEventListener("visibilitychange", onPlace);
      for (const touch of touches) {
        page.removeEventListener(touch, onTouch, true);
      }
      listeners.clear();
    },
  };
}
