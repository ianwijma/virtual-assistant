// One request to the server, and its answer or a readable error. Shared by the
// assistants, AI providers and speech pages.

import type {
  AdminRefused,
  AdminRefusedReason,
  Bridge,
  Messages,
  PermissionDenied,
} from "@heem/bridge";
import { LAST_ASSISTANT } from "./texts";

const REFUSALS: Record<AdminRefusedReason, string> = {
  not_found: "The server could not find it.",
  last_admin: "The last remaining admin cannot be removed.",
  last_assistant: LAST_ASSISTANT,
  not_to_yourself: "That cannot be done to yourself.",
  invalid_value: "The server did not accept that value.",
  already_sent: "That was already sent.",
  report_changed: "The report changed in the meantime.",
  gallery_changed: "The gallery changed in the meantime.",
  no_git_hub_token: "No GitHub token is set up.",
  token_not_accepted: "GitHub does not accept this token.",
  token_lacks_right: "This token may not create issues.",
  service_failed: "The server could not do that now.",
  link_not_valid: "The link is not valid.",
};

/** The words for a refusal. */
function refusalWords(body: AdminRefused): string {
  const words = REFUSALS[body.reason] ?? "The server refused.";
  return body.detail ? `${words} ${body.detail}` : words;
}

/**
 * Sends the request and returns the body of the answer. Throws an `Error`
 * with readable words when the server refuses or answers something else.
 */
export async function ask<
  Sent extends keyof Messages,
  Expected extends keyof Messages,
>(
  bridge: Bridge,
  type: Sent,
  body: Messages[Sent],
  expectedType: Expected,
): Promise<Messages[Expected]> {
  const answer = await bridge.request(type, body);
  if (answer.type === expectedType) return answer.body as Messages[Expected];
  if (answer.type === "admin.refused") {
    throw new Error(refusalWords(answer.body as AdminRefused));
  }
  if (answer.type === "permission.denied") {
    const denied = answer.body as PermissionDenied;
    throw new Error(denied.reason || "You may not do that.");
  }
  throw new Error("The server answered something unexpected.");
}
