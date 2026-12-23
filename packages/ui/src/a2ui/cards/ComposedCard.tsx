import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../core/button/Button";
import { NoteError } from "../../core/label/Label";
import { cx } from "../../core/shared/hooks";
import { Surface } from "../../core/surface/Surface";
import { type A2uiMessage, A2uiScreen } from "../A2uiScreen";
import { useCardHost } from "./CardHost";
import { composedCatalogs } from "./composedCatalogs";
import { type CardAround, CardAroundContext, householdNames } from "./drawing";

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
};

// The places in a card's data where a person entered something. Kept as long as
// the card's messages, so that a card that is drawn again still knows them.
const enteredPlaces = new WeakMap<readonly A2uiMessage[], Set<string>>();

function enteredPlacesOf(messages: readonly A2uiMessage[]): Set<string> {
  const known = enteredPlaces.get(messages) ?? new Set<string>();
  enteredPlaces.set(messages, known);
  return known;
}

/** The ready-made cards that are drawn as a row. */
const rowComponents = new Set(["MediaPlayer"]);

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
}: ComposedCardProps) {
  const host = useCardHost();
  const hostRef = useRef(host);
  hostRef.current = host;
  const catalogs = useMemo(
    () => composedCatalogs((address) => hostRef.current.openUrl?.(address)),
    [],
  );
  // Only the values from before this drawing are put in: after that the card
  // keeps its own.
  const [valuesBefore] = useState(() => readEnteredValues?.());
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

  const around = useMemo<CardAround>(
    () => ({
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
    [locked, offByPart, state, waitingButton, messages],
  );

  if (undrawable) {
    return (
      <NoteError className={noteGround}>
        This card could not be shown.
      </NoteError>
    );
  }
  // A card that is one ready-made row has the ground of that row, not two.
  const isRow = rowComponents.has(rootKindOf(messages));
  const Ground = isRow ? "div" : Surface;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a card is a group, not a set of form fields
    <div
      ref={frame}
      role="group"
      aria-label="Card"
      aria-busy={state === "waiting" || undefined}
      tabIndex={-1}
      // As wide as a card's sheet, and never wider than its place. Relative:
      // the hidden words of its state stay in it when its place scrolls.
      className="relative flex w-[calc(var(--s-16)*6)] max-w-full flex-col gap-2 outline-none"
    >
      <Ground
        inert={locked && !(offByPart && state === "answered")}
        className={cx("flex min-w-[0] flex-col text-text", !isRow && "p-4")}
      >
        <CardAroundContext.Provider value={around}>
          <A2uiScreen
            layout={messages}
            catalogs={catalogs}
            dataModel={valuesBefore}
            onDataModelChange={onValuesChange}
            onAction={(name, actionValues, entered) => {
              if (!locked) onAnswer?.(name, actionValues, entered);
            }}
            onLayoutError={() => setUndrawable(true)}
          />
        </CardAroundContext.Provider>
      </Ground>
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
