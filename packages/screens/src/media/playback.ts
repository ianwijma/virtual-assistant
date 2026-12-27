import type { Bridge, MediaPlayReady } from "@heem/bridge";
import type {
  MediaPlayback,
  MediaPlayerCard,
  PlayerState,
  YoutubeMessage,
} from "@heem/ui";

/** Where the page loads media from: the app's own relay on this device. */
export type MediaRelay = {
  /** The start of the addresses of streams and covers. It holds a key. */
  mediaAddress: () => Promise<string>;
  /** The start of the address of the page with YouTube's player. */
  youtubeAddress: () => Promise<string>;
};

export type PlaybackParts = {
  bridge: Bridge;
  relay: MediaRelay;
  /** The one sound element. A test gives its own. */
  createAudio?: () => HTMLAudioElement;
  /** This player starts to play, or goes on. */
  onStart?: (playerId: string) => void;
};

/** How long the server may take to say how an item is played. */
const replyWaitMs = 15_000;
/** How long YouTube's player may take to say anything. */
const youtubeWaitMs = 15_000;
/** A stream that ends this long before its end was cut off. */
const cutOffSeconds = 5;
/** After playing this long, a new token may be asked for again. */
const settledSeconds = 5;
/** How long Chat may take to draw the card the playing row asks for. */
const showWaitMs = 1000;
/** How long the playing row stays after a pause (decision 2059). */
const pausedRowMs = 10 * 60_000;
/** How often the clock is looked at: a sleeping computer holds a timer back. */
const clockCheckMs = 30_000;
/** A seek may land this long before the chosen place. */
const placeSlackSeconds = 2;
const maxPlaceTries = 3;
/** `HTMLMediaElement.HAVE_FUTURE_DATA`. */
const canPlayOn = 3;
/** `MediaError.MEDIA_ERR_DECODE`. */
const decodeError = 3;

// The server's addresses for a stream and a cover. Nothing else is loaded.
const streamPath = /^\/media\/stream\/[0-9a-f]{64}$/;
const coverPath = /^\/media\/cover\/[0-9a-f]{64}$/;
const youtubeVideoId = /^[A-Za-z0-9_-]{11}$/;

/** The player that has the sound, or YouTube's frame, now. */
type Running = {
  player: MediaPlayerCard;
  /** The person wants it to play: false once paused. */
  wantsPlay: boolean;
  /** The sound element plays this player's item. */
  hasSound: boolean;
  /** Some of it has been heard, so there is something to go on with. */
  wasHeard: boolean;
  /** Where the element was when it last told its time. */
  heardAt: number;
  /** How often it was brought back to the kept place without getting there. */
  placeTries: number;
  /** Its stream no longer works: playing asks for a new one. */
  streamLost: boolean;
  /** Where it went on after the last new token. Nothing: none was asked. */
  renewedAt?: number;
  /** When it was paused, by the clock. Nothing: it plays, or is about to. */
  pausedAt?: number;
  youtubeTimer?: ReturnType<typeof setTimeout>;
};

/**
 * The one playback of the app. It owns the one sound element, so one player
 * sounds at a time and music goes on when its card is no longer on the screen.
 * No address is ever logged: it holds the relay's key and a play token.
 */
export function createPlayback({
  bridge,
  relay,
  createAudio = () => new Audio(),
  onStart,
}: PlaybackParts): MediaPlayback & {
  stop: () => void;
  /** This player does not start by itself here: it did in another window. */
  passOver: (playerId: string) => void;
} {
  const states = new Map<string, PlayerState>();
  const appeared = new Set<string>();
  const onScreen = new Map<string, number>();
  const listeners = new Set<() => void>();
  let running: Running | undefined;
  let cardToShow: string | undefined;
  let showTimer: ReturnType<typeof setTimeout> | undefined;
  let volume = 1;
  // Counts the loads, so an answer to an earlier one is ignored.
  let loads = 0;
  let audio: HTMLAudioElement | undefined;

  const runs = (playerId: string) => running?.player.playerId === playerId;

  let rowTimer: ReturnType<typeof setTimeout> | undefined;
  /** How long the row of the paused player still stays. Nothing: it plays. */
  const rowTimeLeft = () =>
    running?.pausedAt === undefined
      ? undefined
      : running.pausedAt + pausedRowMs - Date.now();

  /** Tells the row when its time after a pause is over. */
  const watchPause = () => {
    clearTimeout(rowTimer);
    document.removeEventListener("visibilitychange", watchPause);
    const left = rowTimeLeft();
    if (left === undefined) return;
    if (left > 0) {
      rowTimer = setTimeout(watchPause, Math.min(left, clockCheckMs));
      document.addEventListener("visibilitychange", watchPause);
      return;
    }
    for (const listener of listeners) listener();
  };

  const change = (playerId: string, changed: Partial<PlayerState>) => {
    const state = states.get(playerId);
    if (!state) return;
    states.set(playerId, { ...state, ...changed });
    // Looking for another place is not playing: the pause goes on.
    if (running && runs(playerId)) {
      if (changed.status === "playing") {
        running.pausedAt = undefined;
        if (!state.isYoutube) running.wasHeard = true;
      }
      if (changed.status === "paused") running.pausedAt ??= Date.now();
    }
    if (changed.status) watchPause();
    for (const listener of listeners) listener();
  };

  /** The player whose sound the element has, for the element's events. */
  const sounding = () => (running?.hasSound ? running : undefined);

  const silence = () => {
    if (!audio) return;
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  };

  /** The running player stops where it is, and keeps its place. */
  const letGo = () => {
    if (!running) return;
    const { playerId } = running.player;
    clearTimeout(running.youtubeTimer);
    const state = states.get(playerId);
    running = undefined;
    loads += 1;
    silence();
    change(playerId, {
      youtubeFrameAddress: undefined,
      status: state?.status === "unplayable" ? "unplayable" : "paused",
    });
  };

  const cannotPlay = (own: Running) => {
    own.wantsPlay = false;
    own.hasSound = false;
    clearTimeout(own.youtubeTimer);
    silence();
    change(own.player.playerId, {
      status: "unplayable",
      youtubeFrameAddress: undefined,
    });
  };

  const startSound = (own: Running, element: HTMLAudioElement) => {
    element.play().catch((error: unknown) => {
      // The webview wants a press first: the play button waits for it. Any
      // other failure comes as the element's own `error`.
      if (
        running === own &&
        error instanceof DOMException &&
        error.name === "NotAllowedError"
      ) {
        own.wantsPlay = false;
        change(own.player.playerId, { status: "paused" });
      }
    });
  };

  /** Asks how the item is played. Nothing: no answer came. */
  const askToPlay = async (
    source_id: string,
    item_id: string,
  ): Promise<MediaPlayReady | "refused" | undefined> => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      const reply = await Promise.race([
        bridge.request("media.play", { source_id, item_id }),
        new Promise<undefined>((resolve) => {
          timer = setTimeout(() => resolve(undefined), replyWaitMs);
        }),
      ]);
      if (!reply) return undefined;
      if (reply.type === "media.play_ready") {
        return reply.body as MediaPlayReady;
      }
      // Home could not do it now. That says nothing of the item.
      const { reason } = reply.body as { reason?: string };
      return reason === "service_failed" ? undefined : "refused";
    } catch {
      return undefined;
    } finally {
      clearTimeout(timer);
    }
  };

  const load = async (
    player: MediaPlayerCard,
    itemIndex: number,
    startAt: number,
    renewedAt?: number,
  ) => {
    const item = player.items[itemIndex];
    if (!item) return;
    const { playerId } = player;
    onStart?.(playerId);
    // Music was playing, here or in the player it takes over from: the row
    // outside Chat stays while the next one loads.
    const wasHeard = running?.wasHeard ?? false;
    // One player at a time: the one before stops.
    if (!runs(playerId)) letGo();
    clearTimeout(running?.youtubeTimer);
    const own: Running = {
      player,
      wantsPlay: true,
      hasSound: false,
      wasHeard,
      heardAt: startAt,
      placeTries: 0,
      streamLost: false,
      renewedAt,
    };
    running = own;
    loads += 1;
    const load = loads;
    silence();
    const before = states.get(playerId);
    states.set(playerId, {
      itemIndex,
      status: "waiting",
      positionSeconds: startAt,
      durationSeconds: item.duration_seconds,
      coverAddress:
        before?.itemIndex === itemIndex ? before.coverAddress : undefined,
      isYoutube: item.media_kind === "video",
    });
    change(playerId, {});

    const ready = await askToPlay(item.source_id, item.item_id);
    if (load !== loads) return;
    if (ready === "refused") return cannotPlay(own);
    if (!ready) {
      // Home did not answer. That says nothing of the item: play tries again.
      own.wantsPlay = false;
      own.streamLost = true;
      change(playerId, { status: "paused" });
      return;
    }
    if (ready.playback.type === "youtube") {
      await showYoutube(own, load, ready.playback.video_id);
      return;
    }
    const { stream_url } = ready.playback;
    const base = await relay.mediaAddress().catch(() => undefined);
    if (load !== loads) return;
    if (!base || !streamPath.test(stream_url)) return cannotPlay(own);
    const cover = ready.cover_url;
    change(playerId, {
      isYoutube: false,
      coverAddress:
        cover && coverPath.test(cover) ? `${base}${cover}` : undefined,
    });
    const element = audio ?? hear(createAudio());
    audio = element;
    element.volume = volume;
    element.src = `${base}${stream_url}`;
    own.hasSound = true;
    if (own.wantsPlay) startSound(own, element);
    else change(playerId, { status: "paused" });
  };

  const showYoutube = async (own: Running, load: number, videoId: string) => {
    const { playerId } = own.player;
    const base = await relay.youtubeAddress().catch(() => undefined);
    if (load !== loads) return;
    if (!base || !youtubeVideoId.test(videoId)) return cannotPlay(own);
    change(playerId, { isYoutube: true });
    // Its terms: a person sees the video the whole time. The card or the window
    // can have gone while home answered.
    if (!onScreen.has(playerId) || document.visibilityState === "hidden") {
      return letGo();
    }
    own.youtubeTimer = setTimeout(() => {
      if (running === own) cannotPlay(own);
    }, youtubeWaitMs);
    change(playerId, { youtubeFrameAddress: `${base}/youtube/${videoId}` });
  };

  /**
   * The stream broke. Its token may have ended, so a new one is asked for,
   * once, and it goes on from the same place. When that breaks too, the music
   * server may be out of reach for a while: it waits there for a press of play.
   */
  const streamBroke = (own: Running) => {
    const { playerId } = own.player;
    const state = states.get(playerId);
    if (!state) return;
    if (audio?.error?.code === decodeError) {
      // The sound came, and it is not one this device can play.
      cannotPlay(own);
    } else if (!own.wantsPlay || own.renewedAt !== undefined) {
      // The element gives one error for a server that is away and for a format
      // it does not know, so the words fit both and play stays.
      const couldNotPlay = own.wantsPlay;
      own.wantsPlay = false;
      own.streamLost = true;
      own.hasSound = false;
      silence();
      change(playerId, { status: "paused", couldNotPlay });
    } else {
      void load(
        own.player,
        state.itemIndex,
        state.positionSeconds,
        state.positionSeconds,
      );
    }
  };

  const tellStatus = (playerId: string, status: PlayerState["status"]) => {
    if (states.get(playerId)?.status !== status) change(playerId, { status });
  };

  /** Tells what the element does now, from its own state. */
  const tellElement = (own: Running, element: HTMLAudioElement) => {
    // These two have events of their own.
    if (element.error || element.ended) return;
    if (!element.paused) own.wantsPlay = true;
    const { playerId } = own.player;
    if (element.seeking) tellStatus(playerId, "waiting");
    else if (!own.wantsPlay) tellStatus(playerId, "paused");
    else if (!element.paused && element.readyState >= canPlayOn) {
      tellStatus(playerId, "playing");
    } else tellStatus(playerId, "waiting");
  };

  const keptPlace = (own: Running) =>
    states.get(own.player.playerId)?.positionSeconds ?? 0;

  /**
   * The element is before the place that is kept. Its time only moves on by
   * itself, so it lost the place: a new source, or one that broke.
   */
  const isBehind = (own: Running, element: HTMLAudioElement) =>
    element.currentTime < keptPlace(own) - placeSlackSeconds;

  /**
   * Brings the element back to the kept place. False: it is there, or it does
   * not go there after a few tries, since not every stream can.
   */
  const putBack = (own: Running, element: HTMLAudioElement): boolean => {
    if (!isBehind(own, element) || own.placeTries >= maxPlaceTries) {
      return false;
    }
    own.placeTries += 1;
    element.currentTime = keptPlace(own);
    return true;
  };

  /** Follows the sound element. Every event is about the running player. */
  const hear = (element: HTMLAudioElement): HTMLAudioElement => {
    const on = (event: string, act: (own: Running, id: string) => void) =>
      element.addEventListener(event, () => {
        const own = sounding();
        if (own) act(own, own.player.playerId);
      });
    on("durationchange", (_, id) => {
      if (Number.isFinite(element.duration)) {
        change(id, { durationSeconds: element.duration });
      }
    });
    // A new source starts at 0, and goes to the kept place from there.
    on("loadedmetadata", (own) => putBack(own, element));
    on("timeupdate", (own, id) => {
      const state = states.get(id);
      if (!state || element.seeking || element.ended) return;
      const position = element.currentTime;
      const movesOn = !element.paused && position > own.heardAt;
      own.heardAt = position;
      if (isBehind(own, element)) {
        // The kept place holds, also for a source that broke and says 0. When
        // it cannot be reached, it holds until sound is heard elsewhere.
        if (element.paused || putBack(own, element) || !movesOn) return;
      } else {
        own.placeTries = 0;
      }
      // What moves on is heard, whatever the element says of it.
      if (movesOn) {
        own.wantsPlay = true;
        tellStatus(id, "playing");
      }
      if (
        own.renewedAt !== undefined &&
        position > own.renewedAt + settledSeconds
      ) {
        own.renewedAt = undefined;
      }
      // The words change once a second, and so does what is drawn.
      if (Math.floor(position) !== Math.floor(state.positionSeconds)) {
        change(id, { positionSeconds: position });
      }
    });
    on("playing", (own, id) => {
      own.wantsPlay = true;
      if (!element.seeking) tellStatus(id, "playing");
    });
    for (const event of ["waiting", "seeking"]) {
      on(event, (own, id) => {
        own.heardAt = element.currentTime;
        tellStatus(id, "waiting");
      });
    }
    // WebKit does not send `playing` after a seek, so each of these, and the
    // time that moves on, tells what the element does.
    for (const event of ["play", "seeked", "canplay", "canplaythrough"]) {
      on(event, (own) => tellElement(own, element));
    }
    // Also a pause from outside, such as a key of the keyboard.
    on("pause", (own, id) => {
      if (element.ended || element.error) return;
      own.wantsPlay = false;
      if (!element.seeking) change(id, { status: "paused" });
    });
    on("error", (own) => streamBroke(own));
    on("ended", (own, id) => {
      const state = states.get(id);
      if (!state) return;
      const length = state.durationSeconds;
      if (
        length !== undefined &&
        element.currentTime < length - cutOffSeconds
      ) {
        streamBroke(own);
        return;
      }
      if (state.itemIndex + 1 < own.player.items.length) {
        void load(own.player, state.itemIndex + 1, 0);
        return;
      }
      // The last one ended: nothing plays any more. Its card can start again.
      letGo();
      change(id, { positionSeconds: 0 });
    });
    return element;
  };

  const play: MediaPlayback["play"] = (player) => {
    const { playerId } = player;
    const state = states.get(playerId);
    if (state?.status === "unplayable") return;
    if (running && runs(playerId) && running.hasSound && audio) {
      onStart?.(playerId);
      running.wantsPlay = true;
      // Before its metadata there is no place to go to: that event does it.
      if (audio.readyState > 0) putBack(running, audio);
      startSound(running, audio);
      return;
    }
    // YouTube keeps no place of ours: it starts again.
    const startAt = state?.isYoutube ? 0 : (state?.positionSeconds ?? 0);
    void load(player, state?.itemIndex ?? 0, startAt);
  };

  const closeYoutube = (playerId: string) => {
    if (runs(playerId) && states.get(playerId)?.isYoutube) letGo();
  };

  return {
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    stateOf: (playerId) => states.get(playerId),
    musicPlayer: () => {
      if (!running?.wasHeard) return undefined;
      if ((rowTimeLeft() ?? 1) <= 0) return undefined;
      const state = states.get(running.player.playerId);
      return state && !state.isYoutube && state.status !== "unplayable"
        ? running.player
        : undefined;
    },
    close: (playerId) => {
      if (runs(playerId)) letGo();
    },
    showCard: (playerId) => {
      clearTimeout(showTimer);
      cardToShow = playerId;
      if (playerId !== undefined) {
        // A card that is gone does not answer, and is not asked for later.
        showTimer = setTimeout(() => {
          cardToShow = undefined;
        }, showWaitMs);
      }
      for (const listener of listeners) listener();
    },
    cardToShow: () => cardToShow,
    isDrawn: (playerId) => onScreen.has(playerId),
    volume: () => volume,
    setVolume: (next) => {
      volume = Math.min(1, Math.max(0, next));
      if (audio) audio.volume = volume;
      for (const listener of listeners) listener();
    },
    appear: (player) => {
      if (appeared.has(player.playerId)) return;
      appeared.add(player.playerId);
      void load(player, 0, 0);
    },
    play,
    pause: (playerId) => {
      if (!running || !runs(playerId)) return;
      running.wantsPlay = false;
      if (running.hasSound) audio?.pause();
    },
    playItem: (player, itemIndex) => {
      if (player.items[itemIndex]) void load(player, itemIndex, 0);
    },
    seek: (playerId, positionSeconds) => {
      const state = states.get(playerId);
      if (!state || state.isYoutube || state.status === "unplayable") return;
      const position = Math.min(
        state.durationSeconds ?? positionSeconds,
        Math.max(0, positionSeconds),
      );
      change(playerId, { positionSeconds: position });
      // Another seek during the wait takes the place of the first.
      const own = runs(playerId) ? sounding() : undefined;
      if (!own || !audio) return;
      own.placeTries = 0;
      audio.currentTime = position;
    },
    onScreen: (playerId) => {
      onScreen.set(playerId, (onScreen.get(playerId) ?? 0) + 1);
      for (const listener of listeners) listener();
      return () => {
        const left = (onScreen.get(playerId) ?? 1) - 1;
        if (left > 0) {
          onScreen.set(playerId, left);
          return;
        }
        onScreen.delete(playerId);
        closeYoutube(playerId);
        for (const listener of listeners) listener();
      };
    },
    closeYoutube,
    hearYoutube: (playerId, message: YoutubeMessage) => {
      if (!running || !runs(playerId)) return;
      if (!states.get(playerId)?.youtubeFrameAddress) return;
      if (message.message_kind === "youtube_error") {
        cannotPlay(running);
        return;
      }
      clearTimeout(running.youtubeTimer);
      const { player_state } = message;
      change(playerId, {
        status:
          player_state === "playing" || player_state === "waiting"
            ? player_state
            : "paused",
        positionSeconds: message.position_seconds,
        durationSeconds: message.duration_seconds || undefined,
      });
    },
    stop: letGo,
    passOver: (playerId) => {
      appeared.add(playerId);
    },
  };
}
