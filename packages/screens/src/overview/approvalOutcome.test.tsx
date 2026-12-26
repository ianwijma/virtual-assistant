// @vitest-environment jsdom
import type { Notification } from "@heem/bridge";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { timelineEntriesFromNotifications } from "../timeline/entries";
import { NotificationRow } from "./NotificationRow";

beforeAll(() => {
  // jsdom has none; the row asks for it.
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

afterEach(cleanup);

function approval(fields: Partial<Notification>): Notification {
  return {
    notification_id: "a1",
    owner: { type: "person", person: "ian" },
    kind: "approval",
    source_name: "assistant",
    title: "Send the email to Sam?",
    body: "",
    arrived_at: 0,
    section: "settled",
    needs_answer: true,
    seen_by: ["ian"],
    waiting_for_source: false,
    ...fields,
  };
}

test.each(["Approved", "Refused", "Expired"])(
  "a settled approval says %s in the Overview and the Timeline",
  (answer) => {
    const settled = approval({ answer_text: answer });
    render(<NotificationRow notification={settled} now={1} />);
    expect(screen.getByText(answer)).toBeTruthy();
    expect(timelineEntriesFromNotifications([settled])[0].approvalOutcome).toBe(
      answer,
    );
  },
);

test("an open approval and a reply to a message have no such label", () => {
  const others = [
    approval({ section: "needs_attention" }),
    approval({ kind: "notification", answer_text: "On my way" }),
  ];
  for (const entry of timelineEntriesFromNotifications(others)) {
    expect(entry.approvalOutcome).toBeUndefined();
  }
});
