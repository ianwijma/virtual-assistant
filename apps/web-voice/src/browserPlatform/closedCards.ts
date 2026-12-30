import type { Bridge, DeviceClosedCards, Envelope } from "@heem/bridge";
import type { ClosedCards } from "@heem/screens";

/** The cards about the voice that the person closed, kept in the saved copy. */
export function createClosedCards(bridge: Bridge): ClosedCards {
  const cardsIn = async (asked: Promise<Envelope>) => {
    const { type, body } = await asked;
    if (type !== "device_copy.closed_cards") {
      throw new Error("the closed cards cannot be read or kept");
    }
    return body as DeviceClosedCards;
  };
  const read = () =>
    cardsIn(bridge.request("device_copy.closed_cards_read", {}));
  return {
    isClosed: async (name) => (await read()).card_names.includes(name),
    async close(card_name) {
      await cardsIn(bridge.request("device_copy.card_close", { card_name }));
    },
    closedWakeWordPhrases: async () => (await read()).wake_word_phrases,
    async closeWakeWordCard(wake_word_phrase) {
      await cardsIn(
        bridge.request("device_copy.wake_word_card_close", {
          wake_word_phrase,
        }),
      );
    },
  };
}
