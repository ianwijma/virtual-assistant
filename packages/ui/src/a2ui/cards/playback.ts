// What a media player card needs from the app: one playback for the whole app,
// above the screens. The cards only show it and steer it.

import type { A2uiMessage } from "../A2uiScreen";

/** One track or video, as `media.find` gives it and the card holds it. */
export type PlayerItem = {
  source_id: string;
  item_id: string;
  title: string;
  artist_name?: string;
  album_name?: string;
  duration_seconds?: number;
  media_kind: "audio" | "video";
};

/** A player card, and what it can play in a row. */
export type MediaPlayerCard = { playerId: string; items: PlayerItem[] };

export type PlayerState = {
  /** The item whose turn it is. */
  itemIndex: number;
  /** `waiting`: it loads, or looks for the chosen place. */
  status: "waiting" | "playing" | "paused" | "unplayable";
  /** It is paused because it could not play. Play tries again. */
  couldNotPlay?: boolean;
  positionSeconds: number;
  durationSeconds?: number;
  /** The cover picture, at an address the page can load. */
  coverAddress?: string;
  /** Played by YouTube's own player, which has its own controls. */
  isYoutube: boolean;
  /** The page with YouTube's player. While it is set the card must show it. */
  youtubeFrameAddress?: string;
};

/** What the page around YouTube's player says. */
export type YoutubeMessage =
  | {
      message_kind: "youtube_state";
      player_state:
        | "waiting"
        | "playing"
        | "paused"
        | "ended"
        | "autoplay_blocked";
      position_seconds: number;
      duration_seconds: number;
    }
  | { message_kind: "youtube_error"; error_code: number };

export type MediaPlayback = {
  /** Calls the listener after every change. Gives the way to stop. */
  subscribe: (listener: () => void) => () => void;
  /** The same object until something changes. Nothing before it first played. */
  stateOf: (playerId: string) => PlayerState | undefined;
  /**
   * The player whose music plays, or is paused so that it can go on. Nothing
   * before it is first heard, after its last track, for YouTube, when it was
   * closed, and when it has been paused for a while.
   */
  musicPlayer: () => MediaPlayerCard | undefined;
  /** Closes a player: it stops, and keeps its place. */
  close: (playerId: string) => void;
  /** Asks the player's card to come into view, if it is drawn soon. */
  showCard: (playerId: string | undefined) => void;
  /** The player whose card is asked for. The card answers with nothing. */
  cardToShow: () => string | undefined;
  /** From 0 to 1, for every player. */
  volume: () => number;
  setVolume: (volume: number) => void;
  /** The card is there: it starts by itself, the first time only. */
  appear: (player: MediaPlayerCard) => void;
  /** Goes on, or takes the playing over from another player. */
  play: (player: MediaPlayerCard) => void;
  pause: (playerId: string) => void;
  playItem: (player: MediaPlayerCard, itemIndex: number) => void;
  seek: (playerId: string, positionSeconds: number) => void;
  /**
   * The card is on the screen, so it can show YouTube's player. Gives the way
   * to say that it is gone, which stops YouTube.
   */
  onScreen: (playerId: string) => () => void;
  /** Whether a card with this player is on the screen now. */
  isDrawn: (playerId: string) => boolean;
  /** Stops YouTube's player and takes its frame away. */
  closeYoutube: (playerId: string) => void;
  /** Something YouTube's own frame said. The card has checked who said it. */
  hearYoutube: (playerId: string, message: YoutubeMessage) => void;
};

/** The id of a player: its card, its place in the card's data and its own id. */
export function playerIdOf(
  cardId: string,
  dataPath: string,
  componentId: string,
): string {
  return `${cardId} ${dataPath} ${componentId}`;
}

/** The media players of a card that arrived, before anything of it is drawn. */
export function mediaPlayersOf(
  messages: readonly A2uiMessage[],
): MediaPlayerCard[] {
  return messages.flatMap((message) => {
    const surface = message.createSurface as
      | { surfaceId?: unknown; components?: unknown }
      | undefined;
    if (!Array.isArray(surface?.components)) return [];
    return surface.components.flatMap((component) =>
      component?.component === "MediaPlayer" && Array.isArray(component.items)
        ? [
            {
              playerId: playerIdOf(
                String(surface.surfaceId),
                "/",
                String(component.id),
              ),
              items: component.items as PlayerItem[],
            },
          ]
        : [],
    );
  });
}

/** Reads what a frame said. Nothing when it is not one of our messages. */
export function readYoutubeMessage(said: unknown): YoutubeMessage | undefined {
  if (typeof said !== "object" || said === null) return undefined;
  const message = said as Record<string, unknown>;
  if (message.message_kind === "youtube_error") {
    return typeof message.error_code === "number"
      ? { message_kind: "youtube_error", error_code: message.error_code }
      : undefined;
  }
  const states = ["waiting", "playing", "paused", "ended", "autoplay_blocked"];
  return message.message_kind === "youtube_state" &&
    states.includes(String(message.player_state)) &&
    typeof message.position_seconds === "number" &&
    typeof message.duration_seconds === "number"
    ? (message as YoutubeMessage)
    : undefined;
}
