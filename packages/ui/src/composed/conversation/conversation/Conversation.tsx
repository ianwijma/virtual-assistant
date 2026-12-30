import { CloudSlash, Ear, Sparkle } from "@heem/assets/icons";
import {
  type HTMLAttributes,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  Bubble,
  BubbleTime,
  Chat,
  type ChatTextSize,
} from "../../../core/bubble/Bubble";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { Divider } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import { atFoot, stillFollows, watchChanges, watchReader } from "./follow";
import { LeaveFootContext } from "./leaveFoot";

/** A small word between two days: Today, Yesterday or the date. */
export type DayEntry = { kind: "day"; id: string; label: string };

/** One bubble, on the side of the assistant or of the person. */
export type MessageEntry = {
  kind: "message";
  id: string;
  side: "assistant" | "me";
  text: ReactNode;
  /** The time under the bubble, such as "14:32". */
  time?: string;
  /** The assistant is thinking: three dots. */
  waiting?: boolean;
  /** The message did not go: the bubble, the note "Not sent" and Try again. */
  notSent?: boolean;
  /** Advanced mode: one plain line under an assistant's bubble. */
  advanced?: string;
};

/** A card in line between the bubbles. The card itself is a slot. */
export type CardEntry = {
  kind: "card";
  id: string;
  card: ReactNode;
  /** The large card, in place: the full width of the thread. */
  large?: boolean;
};

export type ConversationEntry = DayEntry | MessageEntry | CardEntry;

export type ConversationProps = Omit<
  HTMLAttributes<HTMLDivElement>,
  "children"
> & {
  entries: ConversationEntry[];
  /** The text of the thread: small, medium or large. */
  textSize?: ChatTextSize;
  /** The assistant hears the person: the ear and "Listening..." under the last bubble. */
  listening?: boolean;
  /** Home cannot be reached: one line in the danger colour after the last bubble. */
  unreachable?: boolean;
  /** Nobody can be heard, so an empty thread does not ask to say something. */
  microphoneMissing?: boolean;
  /** The older words fade out at the top while the thread scrolls. */
  fade?: boolean;
  /** Called with the id of the bubble whose Try again was pressed. */
  onTryAgain?: (id: string) => void;
};

const line = "flex items-center gap-2 px-1 py-1 type-label text-text-2";

// Not built from `line`: its grey colour would win over the danger colour.
const dangerLine =
  "flex items-center gap-2 self-start rounded-xs bg-glass-solid px-2 py-1 type-label text-danger [font-weight:600]!";

/** The sentence of a thread with nothing said yet. */
function EmptySentence(props: { microphoneMissing?: boolean }) {
  return (
    <div className="flex flex-1 items-center justify-center p-4 text-center text-text-2 [font:var(--bubble-font,var(--type-body))]">
      {props.microphoneMissing
        ? "Type below."
        : "Say something, or type below."}
    </div>
  );
}

function Entry({
  entry,
  onTryAgain,
}: {
  entry: ConversationEntry;
  onTryAgain?: (id: string) => void;
}) {
  if (entry.kind === "day") {
    return <Divider word={entry.label} className="my-2" />;
  }
  if (entry.kind === "card") {
    return (
      <div
        className={cx(
          "my-1 min-w-[0]",
          entry.large ? "self-stretch" : "max-w-[80%] self-start",
        )}
      >
        {entry.card}
      </div>
    );
  }
  return (
    <>
      <Bubble side={entry.side} waiting={entry.waiting} error={entry.notSent}>
        {entry.text}
      </Bubble>
      {entry.notSent ? (
        <>
          <BubbleTime side={entry.side} error>
            Not sent. Try again
          </BubbleTime>
          <div className="self-end">
            <Button size="small" onClick={() => onTryAgain?.(entry.id)}>
              Try again
            </Button>
          </div>
        </>
      ) : entry.time ? (
        <BubbleTime side={entry.side}>{entry.time}</BubbleTime>
      ) : null}
      {entry.advanced ? (
        <div className="flex items-center gap-1 self-start px-1 type-caption text-text-2">
          <Icon
            icon={Sparkle}
            className="flex-none"
            style={{ width: "var(--s-3)", height: "var(--s-3)" }}
          />
          <span className="min-w-[0] [overflow-wrap:anywhere]">
            {entry.advanced}
          </span>
        </div>
      ) : null}
    </>
  );
}

/**
 * The chat thread: bubbles of both sides, cards in line, day words, a line
 * while the assistant listens, and one sentence when nothing was said. It
 * scrolls and keeps its newest words at the foot.
 */
export function Conversation({
  entries,
  textSize = "medium",
  listening,
  unreachable,
  microphoneMissing,
  fade = true,
  onTryAgain,
  className,
  ...rest
}: ConversationProps) {
  const scroller = useRef<HTMLDivElement>(null);
  // Older words are cut off at the top: only then does the fade show.
  const [cut, setCut] = useState(false);
  const empty = entries.length === 0 && !listening && !unreachable;

  // Whether the reader sits at the foot: only then do new words pull the thread down.
  const following = useRef(true);
  // Where the thread was at the last scroll, its own or the reader's.
  const lastScrollTop = useRef(0);
  const follow = useCallback(() => {
    const node = scroller.current;
    if (!node || !following.current) return;
    node.scrollTop = node.scrollHeight;
    lastScrollTop.current = node.scrollTop;
  }, []);

  const leaveFoot = useCallback(() => {
    following.current = false;
  }, []);

  const reader = useRef<ReturnType<typeof watchReader>>(undefined);
  useEffect(() => {
    if (!scroller.current) return;
    const watched = watchReader(scroller.current);
    reader.current = watched;
    return watched.stop;
  }, []);

  // Newest at the foot: after a change the thread follows, unless the reader scrolled up.
  useLayoutEffect(() => {
    follow();
    setCut((scroller.current?.scrollTop ?? 0) > 0);
  }, [entries, listening, unreachable, follow]);

  // A card that grows (a stage card) or a scroller that resizes: keep the foot in view while following.
  const changes = useRef<ReturnType<typeof watchChanges>>(undefined);
  useEffect(() => {
    if (!scroller.current) return;
    const watched = watchChanges(scroller.current, follow);
    changes.current = watched;
    return watched.stop;
  }, [follow]);

  return (
    <div
      className={cx("flex min-h-[0] min-w-[0] flex-col", className)}
      {...rest}
    >
      <div
        ref={scroller}
        onScroll={(event) => {
          const node = event.currentTarget;
          const byChange = changes.current?.justChanged() ?? false;
          following.current = stillFollows(
            following.current,
            lastScrollTop.current,
            node,
            !byChange || (reader.current?.moves() ?? false),
          );
          lastScrollTop.current = node.scrollTop;
          // A change moved it away from the foot: back to it.
          if (!atFoot(node)) follow();
          setCut(node.scrollTop > 0);
        }}
        className={cx(
          // Relative: an element hidden from sight, such as the input of a
          // tick, is placed in the thread. Else it makes the window scroll.
          "relative flex min-h-[0] flex-1 flex-col overflow-y-auto [scrollbar-width:thin]",
          fade &&
            cut &&
            "[mask-image:linear-gradient(to_bottom,transparent_0,#000_var(--s-5))]",
        )}
      >
        <Chat textSize={textSize} className={empty ? "flex-1" : "mt-auto"}>
          {empty ? (
            <EmptySentence microphoneMissing={microphoneMissing} />
          ) : null}
          <LeaveFootContext.Provider value={leaveFoot}>
            {entries.map((entry) => (
              <Entry key={entry.id} entry={entry} onTryAgain={onTryAgain} />
            ))}
          </LeaveFootContext.Provider>
          {listening ? (
            <div className={line}>
              <Icon icon={Ear} small />
              Listening…
            </div>
          ) : null}
          {unreachable ? (
            <div className={dangerLine}>
              <Icon icon={CloudSlash} small />
              Cannot reach home right now
            </div>
          ) : null}
        </Chat>
      </div>
    </div>
  );
}
