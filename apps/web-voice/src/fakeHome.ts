// What Ada's home holds on the dev server, for the screens of a personal
// browser. It only answers what is read: no change is kept.
import type {
  ConversationLine,
  ConversationSummary,
  HouseholdList,
  HouseholdTimer,
  Notification,
  VoicePartState,
} from "@heem/bridge";

const MINUTE = 60_000;
const start = Date.now();

const assistant = "juno";

const notification = (
  id: string,
  fields: Partial<Notification> & Pick<Notification, "title" | "body">,
): Notification => ({
  notification_id: id,
  owner: { type: "household" },
  kind: "notification",
  source_name: "Juno",
  arrived_at: start - 5 * MINUTE,
  section: "needs_attention",
  needs_answer: false,
  seen_by: ["ada"],
  waiting_for_source: false,
  ...fields,
});

const notifications: Notification[] = [
  notification("bins", {
    kind: "reminder",
    title: "Bins go out tonight",
    body: "Reminder",
    seen_by: [],
  }),
  notification("tickets", {
    title: "Tickets for Friday",
    body: "Email from the cinema",
    arrived_at: start - 120 * MINUTE,
  }),
  notification("shopping", {
    title: "Shopping was updated",
    body: "Sam added eggs",
    arrived_at: start - 240 * MINUTE,
    section: "settled",
  }),
];

const lists: HouseholdList[] = [
  {
    list_id: "shopping",
    list_name: "Shopping",
    list_kind: "checklist",
    may_make_private: false,
    shared_by_owner: false,
    may_change: true,
    shared_with: [],
    lines: ["Milk", "Eggs", "Bread"].map((item_text) => ({
      item_id: item_text,
      item_text,
      ticked: item_text === "Bread",
      added_by: "ada",
      added_at: start,
    })),
  },
];

const timers: HouseholdTimer[] = [
  {
    timer: {
      timer_id: "pasta",
      kind: "timer",
      label: "Pasta",
      set_on: "device",
      ring_on: "device",
      duration_ms: 10 * MINUTE,
      repeat_days: [],
      next_due_at: start + 8 * MINUTE,
    },
    state: "running",
    switched_on: true,
  },
];

const conversations: ConversationSummary[] = [
  {
    conversation_id: "dinner",
    assistant,
    first_words: "Dinner ideas for Friday",
    last_active_at: start - 180 * MINUTE,
    can_go_on: true,
  },
];

const lines: ConversationLine[] = [
  {
    line: 1,
    from: "typed",
    line_text: "Dinner ideas for Friday",
    said_at: start - 181 * MINUTE,
  },
  {
    line: 2,
    from: "assistant",
    line_text: "How about pasta? You have everything but the basil.",
    said_at: start - 180 * MINUTE,
  },
];

/** Ada has recorded nothing yet. */
const voiceParts: VoicePartState[] = [
  {
    part: { kind: "sentence", index: 1, text: "Glue the sheet to the wall." },
    recordings_kept: 0,
    recordings_needed: 1,
    to_record: true,
  },
  {
    part: {
      kind: "wake_word",
      phrase: "Hey Juno",
      assistant,
      assistant_name: "Juno",
    },
    recordings_kept: 0,
    recordings_needed: 5,
    to_record: true,
  },
];

const closedCards: [type: string, body: object] = [
  "device_copy.closed_cards",
  { card_names: [], wake_word_phrases: [] },
];

/** The answer to each thing that is read: the type and the body of a message. */
export const fakeHomeAnswers: Record<string, [type: string, body: object]> = {
  "device_copy.settings_read": [
    "device_copy.settings",
    { settings: [], waiting_changes: [] },
  ],
  "device_copy.sync_state_read": [
    "device_copy.sync_state",
    {
      copy_up_to_date_at: start,
      waiting_changes: [],
      refused_changes: [],
    },
  ],
  "device_copy.lists_read": ["device_copy.lists", { lists, ended_shares: [] }],
  "device_copy.timers_read": ["device_copy.timers", { timers }],
  "device_copy.timer_rings_read": [
    "device_copy.timer_rings",
    { rings: [], has_timer_to_ring: true },
  ],
  "conversations.list": [
    "conversations.page",
    { conversations, has_more: false },
  ],
  "conversations.read": [
    "conversations.lines",
    { conversation_id: "dinner", assistant, lines, has_more: false },
  ],
  "device_copy.enrolment_read": [
    "device_copy.enrolment",
    { state: { parts: voiceParts } },
  ],
  "device_copy.closed_cards_read": closedCards,
  "device_copy.card_close": closedCards,
  "device_copy.wake_word_card_close": closedCards,
  "devices.household_read": ["devices.household", { household_devices: [] }],
  "clipboard.send_targets_read": [
    "clipboard.send_targets",
    { send_targets: [] },
  ],
};

/** What the core says by itself once a person is signed in, also without home. */
export function sayFakeHome(
  say: (type: string, body: object) => void,
  isAway: boolean,
) {
  for (const one of notifications) {
    const delivery_id = one.notification_id;
    say("notifications.changed", { notification: one, delivery_id });
  }
  if (isAway) return;
  say("assistants.assigned", {
    assistants: [{ assistant, name: "Juno", wake_phrases: [] }],
  });
}

/** Juno's answer to typed words. */
export function answerFakeWords(
  say: (type: string, body: object) => void,
  text: string,
  line: number,
) {
  const spoken = { done: true, assistant };
  say("voice.text", { ...spoken, line, from: "typed", append: text });
  say("voice.text", {
    ...spoken,
    line: line + 1,
    from: "assistant",
    append: "This is the dev server: nobody is home to answer.",
  });
  say("voice.closed", {});
}
