// Development only: a core with made-up lists, timers, notifications and copied
// texts, for pictures of the launcher.
import type { Bridge, Envelope } from "@heem/bridge";
import { bundledLayouts } from "@heem/screens/layouts";

const minute = 60_000;
const now = Date.now();

const list = (list_id: string, list_name: string, lines: string[]) => ({
  list_id,
  list_name,
  list_kind: "checklist",
  may_make_private: false,
  shared_by_owner: false,
  may_change: true,
  shared_with: [],
  lines: lines.map((item_text, place) => ({
    item_id: `${list_id}${place}`,
    item_text,
    ticked: place > 3,
    added_at: now,
  })),
});

const copied = (id: string, plain_text: string, ago: number, app: string) => ({
  clipboard_item_id: id,
  content_kind: "text",
  plain_text,
  copied_at: now - ago * minute,
  pinned: false,
  local_only: false,
  from_password_manager: false,
  source_device_id: "desk",
  source_app_name: app,
});

const notification = (id: string, title: string, source_name: string) => ({
  notification_id: id,
  owner: { type: "person", person: "p1" },
  kind: "notification",
  source_name,
  title,
  body: "",
  arrived_at: now - 9 * minute,
  section: "needs_attention",
  needs_answer: false,
  seen_by: [],
  waiting_for_source: false,
});

const answers: Record<string, (body: never) => unknown> = {
  "device_copy.layout_read": (body: { screen: string }) =>
    bundledLayouts[body.screen],
  "device_copy.lists_read": () => ({
    lists: [
      list("g", "Groceries", [
        "Oat milk",
        "Bread",
        "Tomatoes",
        "Coffee beans",
        "Butter",
      ]),
      list("h", "Hardware store", ["Wood screws", "Sandpaper"]),
      list("w", "Weekend", ["Call the garage", "Plant the bulbs"]),
    ],
  }),
  "device_copy.people_read": () => ({
    people: [{ person_id: "p1", name: "Robin", has_photo: false }],
  }),
  "device_copy.timers_read": () => ({
    timers: [
      {
        timer: {
          timer_id: "t1",
          kind: "timer",
          label: "Pasta",
          duration_ms: 10 * minute,
          next_due_at: now + 7 * minute,
        },
        state: "running",
        switched_on: true,
      },
    ],
  }),
  "device_copy.notifications_read": () => ({
    notifications: [
      notification("n1", "The washing machine is done", "Home"),
      notification("n2", "Parcel arrives between 14:00 and 16:00", "Post"),
    ],
  }),
  "clipboard.device_history_read": () => ({
    clipboard_items: [
      copied(
        "c1",
        "Meeting moved to 15:00, room 3. Bring the printed plan.",
        4,
        "Firefox",
      ),
      copied("c2", "https://example.org/recipes/lemon-pasta", 12, "Firefox"),
      copied("c3", "Oat milk, bread, tomatoes", 48, "Text Editor"),
    ],
  }),
  "clipboard.send_targets_read": () => ({ send_targets: [] }),
};

const chat = (conversation_id: string, first_words: string, ago: number) => ({
  conversation_id,
  assistant: "juno",
  first_words,
  last_active_at: now - ago * minute,
  can_go_on: true,
});
const chatLines = [
  ["typed", "What is on for tomorrow?"],
  ["assistant", "The dentist at 10:30, and a parcel between 14:00 and 16:00."],
  ["typed", "Remind me at 10"],
  ["assistant", "Done. I will remind you at 10:00."],
].map(([from, line_text], place) => ({
  line: place + 1,
  from,
  line_text,
  said_at: now - 6 * minute,
}));
/** The requests whose answer has a name of its own. */
const namedAnswers: Record<string, { type: string; body: unknown }> = {
  "conversations.list": {
    type: "conversations.page",
    body: {
      conversations: [
        chat("k1", "What is on for tomorrow?", 6),
        chat("k2", "How long do I boil an egg?", 190),
        chat("k3", "Help me write to the landlord", 3000),
      ],
      has_more: false,
    },
  },
  "conversations.read": {
    type: "conversations.lines",
    body: {
      conversation_id: "k1",
      assistant: "juno",
      lines: chatLines,
      has_more: false,
    },
  },
};

/** What the core says by itself, once for each listener. */
const events: Record<string, unknown> = {
  "session.welcome": {
    device: "desk",
    person: "p1",
    household_name: "Home",
    // `?server=0.0.1-rc.7`: the server runs that version.
    server_version:
      new URLSearchParams(location.search).get("server") ?? undefined,
  },
  "assistants.assigned": {
    assistants: [{ assistant: "juno", name: "Juno", wake_phrases: [] }],
  },
};

export const sampleCore = {
  send: () => 1,
  request: async (type: string, body: unknown) => {
    const named = namedAnswers[type];
    if (named) return { id: 1, ...named };
    return {
      type: answers[type] ? type.replace(/_read$/, "") : "error",
      id: 1,
      body: answers[type]?.(body as never) ?? {},
    };
  },
  on: (type: string, listener: (body: unknown, envelope: Envelope) => void) => {
    const told = events[type];
    if (told)
      queueMicrotask(() =>
        listener(told, { type, id: 1, body: told } as unknown as Envelope),
      );
    return () => {};
  },
  subscribe: () => () => {},
  close: () => {},
} as unknown as Bridge;
