import type { Notification } from "@heem/bridge";
import { Chip, type ChipKind } from "@heem/ui";

/** The colour of each outcome the server writes on an approval; the rest is grey. */
const outcomeKinds: Record<string, ChipKind> = {
  Approved: "success",
  Refused: "danger",
};

/**
 * How a settled approval ended, in the server's words: "Approved", "Refused",
 * "Expired" or "Counted as no". Undefined for anything else.
 */
export function approvalOutcome(
  notification: Notification,
): string | undefined {
  return notification.kind === "approval" && notification.section === "settled"
    ? notification.answer_text
    : undefined;
}

/** The label at the end of a settled approval: how it was answered. */
export function ApprovalOutcome({ outcome }: { outcome?: string }) {
  if (!outcome) return null;
  return (
    <Chip kind={outcomeKinds[outcome] ?? "label"} dot>
      {outcome}
    </Chip>
  );
}
