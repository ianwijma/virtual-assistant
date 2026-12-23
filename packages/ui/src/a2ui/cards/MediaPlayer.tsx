// The media player card. It shows the one playback of the app and steers it.

import {
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useLeaveFoot } from "../../composed/conversation/conversation/leaveFoot";
import { SheetLayer } from "../../composed/frames/sheet/Sheet";
import { useCardHost } from "./CardHost";
import { useCardAround, type ViewProps } from "./drawing";
import { MediaPlayerRow, MediaPlayerSheet } from "./MediaPlayerParts";
import { OverWindow } from "./OverWindow";
import {
  type MediaPlayback,
  type PlayerItem,
  type PlayerState,
  playerIdOf,
  readYoutubeMessage,
} from "./playback";

const noSubscription = () => () => {};

/** Listens to YouTube's frame, and to nothing else that sends the page words. */
function useYoutubeWords(
  frame: RefObject<HTMLIFrameElement | null>,
  address: string | undefined,
  playback: MediaPlayback | undefined,
  playerId: string,
) {
  useEffect(() => {
    if (!address || !playback) return;
    const { origin } = new URL(address);
    const hear = (event: MessageEvent) => {
      if (!frame.current || event.source !== frame.current.contentWindow)
        return;
      if (event.origin !== origin) return;
      const message = readYoutubeMessage(event.data);
      if (message) playback.hearYoutube(playerId, message);
    };
    window.addEventListener("message", hear);
    return () => window.removeEventListener("message", hear);
  }, [frame, address, playback, playerId]);
}

export function MediaPlayerView({
  props,
  context,
}: ViewProps<{ items?: PlayerItem[] }>) {
  const { playback, covered } = useCardHost();
  const { locked } = useCardAround();
  const items = props.items ?? [];
  const playerId = playerIdOf(
    context.dataContext.surface?.id ?? "",
    context.dataContext.path,
    context.componentModel.id,
  );
  const player = useMemo(() => ({ playerId, items }), [playerId, items]);
  const known = useSyncExternalStore(
    playback?.subscribe ?? noSubscription,
    () => playback?.stateOf(playerId),
  );
  const volume = useSyncExternalStore(
    playback?.subscribe ?? noSubscription,
    () => playback?.volume() ?? 1,
  );
  const item = items[known?.itemIndex ?? 0];
  // Before it first played, it is a player that stands still.
  const state: PlayerState = known ?? {
    itemIndex: 0,
    status: playback ? "paused" : "unplayable",
    positionSeconds: 0,
    durationSeconds: item?.duration_seconds,
    isYoutube: item?.media_kind === "video",
  };
  const { youtubeFrameAddress } = state;

  const place = useRef<HTMLDivElement>(null);
  // Nothing until the sheet opens for the first time.
  const [openedFrom, setOpenedFrom] = useState<HTMLElement | null>(null);
  const [open, setOpen] = useState(false);
  const show = useCallback(() => {
    setOpenedFrom(place.current);
    setOpen(true);
  }, []);
  const close = () => {
    setOpen(false);
    playback?.closeYoutube(playerId);
  };

  // It starts by itself, once, when a person can see it.
  useEffect(() => {
    if (!playback || locked || covered) return;
    const start = () => {
      if (document.visibilityState === "visible") playback.appear(player);
    };
    start();
    document.addEventListener("visibilitychange", start);
    return () => document.removeEventListener("visibilitychange", start);
  }, [playback, locked, covered, player]);

  // YouTube's player is there only while the card and the window are seen.
  useEffect(() => {
    if (!covered) return playback?.onScreen(playerId);
    // What this card opened does not stand over the page in front of it.
    setOpen(false);
  }, [playback, playerId, covered]);
  useEffect(() => {
    if (!youtubeFrameAddress || !playback) return;
    show();
    const hidden = () => {
      if (document.visibilityState === "hidden") {
        playback.closeYoutube(playerId);
      }
    };
    hidden();
    document.addEventListener("visibilitychange", hidden);
    return () => document.removeEventListener("visibilitychange", hidden);
  }, [youtubeFrameAddress, playback, playerId, show]);

  // The video was stopped, by a player that took over for example: its sheet
  // has nothing left to show.
  const videoStopped =
    state.isYoutube && state.status === "paused" && !youtubeFrameAddress;
  useEffect(() => {
    if (videoStopped) setOpen(false);
  }, [videoStopped]);

  // Nobody could stop what plays from a card that takes no touch.
  useEffect(() => {
    if (locked) playback?.close(playerId);
  }, [locked, playback, playerId]);

  // The row outside Chat was touched: this card comes into view, and holds the
  // focus that row had.
  const leaveFoot = useLeaveFoot();
  const asked = useSyncExternalStore(
    playback?.subscribe ?? noSubscription,
    () => playback?.cardToShow() === playerId,
  );
  useEffect(() => {
    if (!asked || covered) return;
    // The thread goes to its end in the first frame it is drawn: after that.
    let drawn = requestAnimationFrame(() => {
      drawn = requestAnimationFrame(() => {
        leaveFoot();
        place.current?.scrollIntoView({ block: "center" });
        place.current?.querySelector("button")?.focus({ preventScroll: true });
        playback?.showCard(undefined);
      });
    });
    return () => cancelAnimationFrame(drawn);
  }, [asked, covered, playback, leaveFoot]);

  const frame = useRef<HTMLIFrameElement>(null);
  useYoutubeWords(frame, youtubeFrameAddress, playback, playerId);

  if (!item) return null;
  const to = (itemIndex: number) =>
    items[itemIndex] ? () => playback?.playItem(player, itemIndex) : undefined;
  const next = to(state.itemIndex + 1);
  const steer = {
    item,
    state,
    onPlay: () => playback?.play(player),
    onPause: () => playback?.pause(playerId),
  };
  return (
    <div ref={place} className="flex w-full min-w-[0] flex-col">
      <MediaPlayerRow
        {...steer}
        place={context.componentModel.id === "root" ? "chat" : "card"}
        onNext={items.length > 1 ? (next ?? null) : undefined}
        disabled={locked}
        onOpen={() => {
          // YouTube's player opens by starting it.
          if (state.isYoutube && state.status !== "unplayable") {
            playback?.play(player);
          } else show();
        }}
      />
      <OverWindow from={openedFrom}>
        <SheetLayer open={open && !locked} onDismiss={close}>
          <MediaPlayerSheet
            {...steer}
            volume={volume}
            onPrevious={to(state.itemIndex - 1)}
            onNext={next}
            onSeek={(position) => playback?.seek(playerId, position)}
            onVolume={(level) => playback?.setVolume(level)}
            onClose={close}
            youtubeFrame={
              youtubeFrameAddress ? (
                <iframe
                  ref={frame}
                  title={item.title}
                  src={youtubeFrameAddress}
                  allow="autoplay; encrypted-media; fullscreen"
                  referrerPolicy="strict-origin-when-cross-origin"
                  className="block size-full border-0"
                />
              ) : undefined
            }
          />
        </SheetLayer>
      </OverWindow>
    </div>
  );
}
