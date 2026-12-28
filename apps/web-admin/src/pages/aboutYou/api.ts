import type {
  AboutYou,
  AboutYouChangedMeanwhile,
  AdminRefused,
  Bridge,
  Envelope,
  PersonDetails,
  RememberedFact,
} from "@heem/bridge";
import { unlessLost } from "../../models/modelStates";
import { refusalLine } from "../member/memberCalls";

/** The server's limits: `LONGEST_FACT` and `MOST_FACTS` in crates/protocol/src/about_you.rs. */
export const LONGEST_FACT = 160;
export const MOST_FACTS = 30;

/**
 * The calls of the page "About you". Each is about the person who is signed in,
 * and gives all that is known about them afterwards.
 */
export type AboutYouApi = {
  read(): Promise<AboutYou>;
  /**
   * `seen` is what the page showed as saved. When something was kept since,
   * nothing is saved: `isSaved` is false, and `known` is what there is now.
   */
  saveDetails(
    seen: PersonDetails,
    details: PersonDetails,
  ): Promise<{ isSaved: boolean; known: AboutYou }>;
  addFact(factText: string): Promise<AboutYou>;
  changeFact(factId: string, factText: string): Promise<AboutYou>;
  removeFact(factId: string): Promise<AboutYou>;
};

/** Why the server did not do it, in one line. */
function refusal(answer: Envelope): Error {
  const { reason, detail } = (answer.body ?? {}) as Partial<AdminRefused>;
  if (answer.type === "admin.refused" && reason === "invalid_value" && detail) {
    return new Error(`This was not saved: ${detail}.`);
  }
  return new Error(refusalLine(answer) ?? "The server gave no answer to this.");
}

export function createServerAboutYouApi(bridge: Bridge): AboutYouApi {
  const ask = async (request: () => Promise<Envelope>) => {
    const answer = await unlessLost(bridge, request);
    if (answer.type !== "about_you.known") throw refusal(answer);
    return answer.body as AboutYou;
  };
  return {
    read: () => ask(() => bridge.request("about_you.read", {})),
    async saveDetails(seen, details) {
      const answer = await unlessLost(bridge, () =>
        bridge.request("about_you.save_details", {
          seen_details: seen,
          details,
        }),
      );
      if (answer.type === "about_you.changed_meanwhile") {
        const { known } = answer.body as AboutYouChangedMeanwhile;
        return { isSaved: false, known };
      }
      if (answer.type !== "about_you.known") throw refusal(answer);
      return { isSaved: true, known: answer.body as AboutYou };
    },
    addFact: (factText) =>
      ask(() => bridge.request("about_you.add_fact", { fact_text: factText })),
    changeFact: (factId, factText) =>
      ask(() =>
        bridge.request("about_you.change_fact", {
          fact_id: factId,
          fact_text: factText,
        }),
      ),
    removeFact: (factId) =>
      ask(() => bridge.request("about_you.remove_fact", { fact_id: factId })),
  };
}

/** For the development build and pictures: kept in memory. */
export function createFakeAboutYouApi(): AboutYouApi {
  let details: PersonDetails = {
    called_name: "Robin",
    birthday: "1990-05-14",
    food_to_avoid: "Meat",
  };
  let facts: RememberedFact[] = [
    {
      fact_id: "f1",
      fact_text: "Mila is my daughter.",
      kept_by_assistant: false,
      kept_at: 1_797_000_000_000,
    },
    {
      fact_id: "f2",
      fact_text: "I work from home on Mondays and Fridays.",
      kept_by_assistant: true,
      assistant_name: "Juno",
      kept_at: 1_797_000_000_000,
    },
  ];
  const known = async (): Promise<AboutYou> => ({ details, facts });
  return {
    read: known,
    async saveDetails(_seen, next) {
      details = next;
      return { isSaved: true, known: await known() };
    },
    addFact(factText) {
      facts = [
        ...facts,
        {
          fact_id: `f${Date.now()}`,
          fact_text: factText,
          kept_by_assistant: false,
          kept_at: Date.now(),
        },
      ];
      return known();
    },
    changeFact(factId, factText) {
      facts = facts.map((one) =>
        one.fact_id === factId
          ? { ...one, fact_text: factText, kept_by_assistant: false }
          : one,
      );
      return known();
    },
    removeFact(factId) {
      facts = facts.filter((one) => one.fact_id !== factId);
      return known();
    },
  };
}
