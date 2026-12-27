import type { ComposedCard } from "@heem/bridge";
import type { CardValues, ComposedCardState } from "@heem/ui";

/** What two windows that show the same conversation tell each other. */
export type PeerMessage =
  /** The mirror: a person pressed a button of a card there. */
  | {
      kind: "answer";
      card: ComposedCard;
      actionName: string;
      actionValues: CardValues;
      enteredValues: CardValues;
    }
  | { kind: "answer_again"; cardId: string }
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
    };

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
