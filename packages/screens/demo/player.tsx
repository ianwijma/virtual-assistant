// A page with the media player card in Chat, on the real playback. Open
// `player.html?relay=http://127.0.0.1:<port>` with something on that port that
// answers like the desktop's media relay. `?play=track`, `album` or `video`
// picks the card, `?scheme=dark` the scheme. `?broken` gives a first token that
// does not work.

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge } from "@heem/bridge";
import {
  Backdrop,
  CardHost,
  type PlayerItem,
  ReducedMotionProvider,
} from "@heem/ui";
import { useMemo } from "react";
import { createRoot } from "react-dom/client";
import { ChatScreen, useConversation, usePlayback } from "../src";
import "./styles.css";

const params = new URLSearchParams(location.search);
const relayAddress = params.get("relay") ?? "http://127.0.0.1:5399";
const kind = params.get("play") ?? "track";

const relay = {
  mediaAddress: async () => `${relayAddress}/media-key`,
  youtubeAddress: async () => `${relayAddress}/youtube-key`,
};

const track = (item_id: string, title: string): PlayerItem => ({
  source_id: "home",
  item_id,
  title,
  media_kind: "audio",
  artist_name: kind === "album" ? "The Paper Boats" : "Field recordings",
  duration_seconds: 270,
});

const shows: Record<string, { asked: string; items: PlayerItem[] }> = {
  track: {
    asked: "Play some rain",
    items: [track("rain", "Rain on the roof")],
  },
  album: {
    asked: "Play the album Slow Harbour",
    items: [
      track("harbour", "Slow harbour"),
      track("lanterns", "Lanterns"),
      track("tide", "Before the tide"),
    ],
  },
  video: {
    asked: "Show me the film with the rabbit",
    items: [
      {
        source_id: "tube",
        item_id: "aqz-KE-bpKQ",
        title: "Big Buck Bunny",
        media_kind: "video",
        artist_name: "Blender",
        duration_seconds: 635,
      },
    ],
  },
};
const { asked, items } = shows[kind] ?? { asked: "", items: [] };

const token = (digit: string) => digit.repeat(64);

/** A bridge that brings one conversation, and answers `media.play`. */
function playerBridge(): Bridge {
  const listeners = new Map<string, ((body: unknown) => void)[]>();
  const bring = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) listener(body);
  };
  let plays = 0;
  const begin = () => {
    bring("voice.text", { line: 1, from: "typed", append: asked, done: true });
    bring("a2ui.card", {
      card_id: "player",
      assistant: "juno",
      a2ui_messages: [
        {
          version: "1.0",
          createSurface: {
            surfaceId: "player",
            components: [
              {
                id: "root",
                component: "MediaPlayer",
                "@catalogId": "heem.local:cards/1",
                items,
              },
            ],
          },
        },
      ],
    });
  };
  return {
    send: () => 1,
    request: async (_: string, { item_id }: { item_id: string }) => {
      plays += 1;
      const works = plays > 1 || !params.has("broken");
      return {
        type: "media.play_ready",
        id: 1,
        body: {
          source_id: "home",
          item_id,
          playback:
            kind === "video"
              ? { type: "youtube", video_id: item_id }
              : {
                  type: "stream",
                  stream_url: `/media/stream/${token(works ? "a" : "0")}`,
                },
          cover_url: kind === "album" ? `/media/cover/${token("c")}` : null,
        },
      };
    },
    on: (type: string, listener: (body: unknown) => void) => {
      listeners.set(type, [...(listeners.get(type) ?? []), listener]);
      // The screen listens now: the words and the card can come.
      if (type === "a2ui.card") setTimeout(begin, 50);
      return () => {};
    },
  } as unknown as Bridge;
}

function Demo() {
  const bridge = useMemo(playerBridge, []);
  const { playback, onCard } = usePlayback(bridge, relay);
  const { entries, sendTyped } = useConversation(bridge, "juno", true, onCard);
  const parts = useMemo(() => ({ playback }), [playback]);
  return (
    <CardHost parts={parts}>
      <Backdrop className="relative h-dvh overflow-hidden">
        <ChatScreen
          assistantName="Juno"
          entries={entries}
          widthClass="narrow"
          conversations={[]}
          onSend={sendTyped}
        />
      </Backdrop>
    </CardHost>
  );
}

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide bg-bg text-text`}
    >
      <HeemIconProvider small>
        <ReducedMotionProvider reduced>
          <Demo />
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>,
  );
}
