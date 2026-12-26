import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../core/button/Button";
import { NoteError } from "../../core/label/Label";
import { cx } from "../../core/shared/hooks";
import { Surface } from "../../core/surface/Surface";
import { type A2uiMessage, A2uiScreen } from "../A2uiScreen";
import { useCardHost } from "./CardHost";
import { type CardInUse, useCardInUse } from "./cardInUse";
import { composedCatalogs } from "./composedCatalogs";
import { type CardAround, CardAroundContext, householdNames } from "./drawing";
import { useGrowAndFold, useInSight, useLargeTime } from "./largeCard";

/** The values of a card, by their place in its data. */
export type CardValues = Record<string, unknown>;

/**
 * `open`: it can be used. `waiting`: an answer is on its way to the server.
 * `unsure`: no result came, though the answer may have arrived, so it stays as
 * it was sent and offers to send that again. `answered`: it stays in sight,
 * switched off.
 */
export type ComposedCardState = "open" | "waiting" | "unsure" | "answered";

export type ComposedCardProps = {
  /** The card, as A2UI 1.0 messages. Keep the same list between draws. */
  messages: readonly A2uiMessage[];
  state?: ComposedCardState;
  /** One line under the card: why its answer was not taken. */
  refusal?: string;
  /** What was entered before, for a card that is drawn again. Read once. */
  readEnteredValues?: () => CardValues | undefined;
  /** Called on each change, so the values outlive the drawing. */
  onValuesChange?: (enteredValues: CardValues) => void;
  /** A button that sends an answer was pressed. */
  onAnswer?: (
    actionName: string,
    actionValues: CardValues,
    enteredValues: CardValues,
  ) => void;
  /** Send the same answer again, from the state `unsure`. */
  onAnswerAgain?: () => void;
  /**
   * All of the card's values, when the assistant changed some: a new object
   * puts them in the card, also over what was entered.
   */
  newValues?: CardValues;
  /** It was asked for and shows large, until its time is over. */
  large?: LargeTime;
  /** Called the first time that a person can see this drawing of the card. */
  onSeen?: (card: HTMLElement) => void;
  /** Gets what a person does with the card while it is drawn, else nothing. */
  onInUse?: (inUse: CardInUse | undefined) => void;
};

export type LargeTime = {
  /** How long it stays large after it was last touched. 0: until it is left. */
  milliseconds: number;
  /** What is left of it. Kept by the caller, so that it outlives the drawing. */
  leftMs: { current: number };
  onOver: () => void;
};

const noTime: LargeTime = {
  milliseconds: 0,
  leftMs: { current: 0 },
  onOver: () => {},
};

// The places in a card's data where a person entered something. Kept as long as
// the card's messages, so that a card that is drawn again still knows them.
const enteredPlaces = new WeakMap<readonly A2uiMessage[], Set<string>>();

function enteredPlacesOf(messages: readonly A2uiMessage[]): Set<string> {
  const known = enteredPlaces.get(messages) ?? new Set<string>();
  enteredPlaces.set(messages, known);
  return known;
}

/** The assistant put values in these places, over what was entered there. */
export function forgetEntered(
  messages: readonly A2uiMessage[],
  changedPlaces: readonly string[],
) {
  const entered = enteredPlacesOf(messages);
  for (const place of entered) {
    if (
      changedPlaces.some(
        (changed) => place === changed || place.startsWith(`${changed}/`),
      )
    )
      entered.delete(place);
  }
}

/** The ready-made cards that are drawn as a row. */
const rowComponents = new Set(["MediaPlayer"]);

/** How many components a card is made of. */
function partCountOf(messages: readonly A2uiMessage[]): number {
  return messages.reduce((count, { createSurface }) => {
    const parts = (createSurface as { components?: unknown[] } | undefined)
      ?.components;
    return count + (parts?.length ?? 0);
  }, 0);
}

/** The kind of the component a card is made of. */
function rootKindOf(messages: readonly A2uiMessage[]): string {
  for (const { createSurface } of messages) {
    const parts = (createSurface as { components?: unknown } | undefined)
      ?.components;
    if (!Array.isArray(parts)) continue;
    const root = parts.find((part) => part?.id === "root");
    if (root) return String(root.component);
  }
  return "";
}

function pointsAtHousehold(messages: readonly A2uiMessage[]): boolean {
  return messages.some((message) => {
    const created = message.createSurface as
      | { components?: { component?: string }[] }
      | undefined;
    return created?.components?.some((part) =>
      householdNames.has(part.component ?? ""),
    );
  });
}

// The thread may lie on the backdrop, where a coloured word needs a solid ground.
const noteGround = "rounded-xs bg-glass-solid px-2 py-1";

/**
 * A card an assistant composed. It looks like the built-in cards. It is
 * answered once and then switched off; a card that cannot be drawn shows one
 * line in its place.
 */
export function ComposedCard({
  messages,
  state = "open",
  refusal,
  readEnteredValues,
  onValuesChange,
  onAnswer,
  onAnswerAgain,
  newValues,
  large,
  onSeen,
  onInUse,
}: ComposedCardProps) {
  const host = useCardHost();
  const hostRef = useRef(host);
  hostRef.current = host;
  const catalogs = useMemo(
    () => composedCatalogs((address) => hostRef.current.openUrl?.(address)),
    [],
  );
  // Only the values from before this drawing are put in: after that the card
  // keeps its own, until the assistant gives it new ones.
  const [before] = useState(() => ({
    values: readEnteredValues?.(),
    newValues,
  }));
  const putIn = newValues === before.newValues ? before.values : newValues;
  const [undrawable, setUndrawable] = useState(false);
  const [waitingButton, setWaitingButton] = useState<string>();
  const locked = state !== "open";
  const offByPart = useMemo(() => pointsAtHousehold(messages), [messages]);

  const frame = useRef<HTMLDivElement>(null);
  const wasLocked = useRef(locked);
  const focusBefore = useRef<Element | null>(null);
  // A press locks the card, which takes the focus from the pressed button. The
  // card itself holds it meanwhile, and gives it back when it is open again.
  useEffect(() => {
    if (wasLocked.current === locked) return;
    wasLocked.current = locked;
    if (locked) {
      frame.current?.focus({ preventScroll: true });
      // Nobody could stop what plays in a card that takes no touch.
      for (const player of frame.current?.querySelectorAll<HTMLMediaElement>(
        "audio, video",
      ) ?? []) {
        player.pause();
      }
    } else if (
      document.activeElement === frame.current &&
      focusBefore.current instanceof HTMLElement
    ) {
      focusBefore.current.focus({ preventScroll: true });
    }
  }, [locked]);

  const { inUse, handlers } = useCardInUse(frame, onInUse);
  const isLarge = large !== undefined;
  const seen = useInSight(frame) && !host.covered;
  const { touched } = useLargeTime({
    ...(large ?? noTime),
    inUse,
    running: isLarge && (seen || large.milliseconds === 0),
  });
  useGrowAndFold(frame, isLarge);
  const onSeenRef = useRef(onSeen);
  onSeenRef.current = onSeen;
  const wasSeen = useRef(false);
  useEffect(() => {
    if (!seen || wasSeen.current || !frame.current) return;
    wasSeen.current = true;
    onSeenRef.current?.(frame.current);
  }, [seen]);
  // Folding takes the pressed button away: the card holds the focus then.
  const focusInside = useRef(false);
  focusInside.current =
    frame.current?.contains(document.activeElement) ?? false;
  useLayoutEffect(() => {
    if (
      !isLarge &&
      focusInside.current &&
      document.activeElement === document.body
    )
      frame.current?.focus({ preventScroll: true });
  }, [isLarge]);

  const around = useMemo<CardAround>(
    () => ({
      large: isLarge,
      locked,
      offByPart,
      // Their buttons act on the real thing and are no answer.
      householdLocked: locked && state !== "answered",
      enteredPlaces: enteredPlacesOf(messages),
      waitingButton: state === "waiting" ? waitingButton : undefined,
      onAnswerPressed: (button) => {
        focusBefore.current = document.activeElement;
        setWaitingButton(button);
      },
    }),
    [isLarge, locked, offByPart, state, waitingButton, messages],
  );

  if (undrawable) {
    return (
      <NoteError className={noteGround}>
        This card could not be shown.
      </NoteError>
    );
  }
  // A card that is one ready-made row, or one large card, has the ground of
  // that one, not two. The element stays the same when a card folds: another
  // one would draw all that is in it afresh.
  const isBare =
    rowComponents.has(rootKindOf(messages)) ||
    (isLarge && partCountOf(messages) === 1);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a card is a group, not a set of form fields
    <div
      ref={frame}
      role="group"
      aria-label="Card"
      aria-busy={state === "waiting" || undefined}
      tabIndex={-1}
      // Also what is touched in a sheet that this card opened comes by here.
      {...handlers}
      onPointerDown={touched}
      onKeyDown={touched}
      onWheel={touched}
      // As wide as a card's sheet, or as its place when it is large, and never
      // wider than its place. Relative: the hidden words of its state stay in
      // it when its place scrolls.
      className={cx(
        "relative flex max-w-full flex-col gap-2 outline-none",
        isLarge ? "w-full" : "w-[calc(var(--s-16)*6)]",
      )}
    >
      <Surface
        inert={locked && !(offByPart && state === "answered")}
        className={cx(
          "flex min-w-[0] flex-col text-text",
          isBare ? "rounded-none! border-0! bg-none! bg-transparent!" : "p-4",
        )}
        {...(isBare ? { "data-surface": undefined } : {})}
      >
        <CardAroundContext.Provider value={around}>
          <A2uiScreen
            layout={messages}
            catalogs={catalogs}
            dataModel={putIn}
            onDataModelChange={onValuesChange}
            onAction={(name, actionValues, entered) => {
              if (!locked) onAnswer?.(name, actionValues, entered);
            }}
            onLayoutError={() => setUndrawable(true)}
          />
        </CardAroundContext.Provider>
      </Surface>
      <span role="status" className="sr-only">
        {state === "answered" ? "Answered" : ""}
      </span>
      {refusal ? <NoteError className={noteGround}>{refusal}</NoteError> : null}
      {state === "unsure" ? (
        <Button
          size="small"
          className="self-start"
          onClick={() => {
            // This button goes; the card holds the focus while it waits.
            frame.current?.focus({ preventScroll: true });
            onAnswerAgain?.();
          }}
        >
          Try again
        </Button>
      ) : null}
    </div>
  );
}
