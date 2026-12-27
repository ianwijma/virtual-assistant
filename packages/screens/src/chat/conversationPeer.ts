import type { ComposedCard } from "@heem/bridge";
import type { CardValues, ComposedCardState } from "@heem/ui";

/** A press on a card in the mirror, which the owner takes once. */
export type CardPress = {
  pressId: string;
  /** In milliseconds since 1970. */
  pressedAt: number;
};

/**
 * How long the owner may take a press. It is shorter than the mirror waits, so
 * a press that the mirror calls not sent is not taken later.
 */
export const pressLastsMs = 1_500;
/** How long the mirror waits for the owner to take a press. */
export const pressWaitMs = 2_500;

/** The mirror: a person pressed a button of a card there. */
type PassedAnswer = CardPress & {
  kind: "answer";
  card: ComposedCard;
  actionName: string;
  actionValues: CardValues;
  enteredValues: CardValues;
};

/**
 * What two windows that show the same conversation tell each other. `signIn`:
 * the sign-in it is about. A window with another one drops the message.
 */
export type PeerMessage = { signIn?: string } & (
  | PassedAnswer
  | ({ kind: "answer_again"; cardId: string } & CardPress)
  /** The owner: it took that press. */
  | { kind: "press_taken"; pressId: string }
  /** The mirror: no finger is on that card any more, or none was. */
  | { kind: "released"; updateId: string }
  /** The owner: new values came. Say when no finger is on the card. */
  | { kind: "wait_for_release"; updateId: string; cardId: string }
  /** The owner: whether the new values are shown. The server was told the same. */
  | { kind: "values_verdict"; updateId: string; shown: boolean }
  /** The owner: what came of the answer to a card. */
  | {
      kind: "card_state";
      cardId: string;
      state: ComposedCardState;
      refusal?: string;
    }
);

/**
 * The other window with the same conversation. One of the two owns it: only
 * the owner answers the cards and tells the server what is shown. The mirror
 * passes on what a person does there, and shows what the owner says.
 */
export type ConversationPeer = {
  role: "owner" | "mirror";
  /** Messages keep their order. */
  send: (message: PeerMessage) => void;
  on: (listener: (message: PeerMessage) => void) => () => void;
  /** Whether the other window is open now. */
  isThere: () => Promise<boolean>;
};
