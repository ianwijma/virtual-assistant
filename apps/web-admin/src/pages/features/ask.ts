import type { Bridge, Envelope, UpdateRefused } from "@heem/bridge";
import { refusalLine } from "../member/memberCalls";

/** The answer's body, or a rejection with one line when it is another reply. */
export async function ask(
  bridge: Bridge,
  type: Parameters<Bridge["request"]>[0],
  body: Parameters<Bridge["request"]>[1],
  expected: string,
): Promise<unknown> {
  const answer: Envelope = await bridge.request(type, body);
  if (answer.type !== expected) {
    if (answer.type === "update.refused") {
      const { reason } = answer.body as UpdateRefused;
      throw new Error(`The server refused this: ${reason}.`);
    }
    throw new Error(
      refusalLine(answer) ?? "The server did not answer as expected.",
    );
  }
  return answer.body;
}
