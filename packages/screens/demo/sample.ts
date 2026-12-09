import type { Notification, Step } from "@heem/bridge";

/** The person the demo is signed in as. */
export const demoPersonId = "ian";

const minute = 60 * 1000;
const hour = 60 * minute;
const day = 24 * hour;

/** The start of the demo's clock: the demo is made relative to it. */
export const demoStart = Date.now();

function notification(
  id: string,
  fields: Partial<Notification> & Pick<Notification, "title" | "arrived_at">,
): Notification {
  return {
    notification_id: id,
    owner: { type: "household" },
    kind: "notification",
    source_name: "assistant",
    body: "",
    section: "needs_attention",
    needs_answer: false,
    seen_by: [demoPersonId],
    waiting_for_source: false,
    ...fields,
  };
}

/** About eight notifications over the three sections and two days. */
export const sampleNotifications: Notification[] = [
  notification("ask-milk", {
    kind: "question",
    title: "Add milk to the shopping list?",
    body: "Asked by Juno",
    arrived_at: demoStart - 5 * minute,
    needs_answer: true,
    seen_by: [],
  }),
  notification("bins", {
    kind: "reminder",
    title: "Bins go out tonight",
    body: "Reminder",
    arrived_at: demoStart - 40 * minute,
  }),
  notification("email", {
    title: "Tickets for Friday",
    body: "Email from the cinema",
    arrived_at: demoStart - 2 * hour,
    seen_by: [],
  }),
  notification("pasta", {
    kind: "timer",
    title: "Pasta",
    body: "Ends at 18:40",
    arrived_at: demoStart - 10 * minute,
    section: "being_worked_on",
  }),
  notification("dentist", {
    kind: "reminder",
    title: "Call the dentist",
    body: "Reminder",
    arrived_at: demoStart - 3 * hour,
    section: "being_worked_on",
    snoozed_until: demoStart + 2 * hour,
  }),
  notification("shopping", {
    title: "Shopping list was updated",
    body: "Sam added eggs",
    arrived_at: demoStart - 4 * hour,
    section: "settled",
  }),
  notification("call", {
    title: "Call with Juno",
    body: "4 minutes",
    arrived_at: demoStart - day - hour,
    section: "settled",
  }),
  notification("backup", {
    title: "Backup finished",
    body: "Nothing needs you",
    arrived_at: demoStart - 3 * day,
    section: "settled",
  }),
];

/** The recorded session: the notifications arrive, one message each. */
export const sampleSteps: Step[] = sampleNotifications.map((entry, index) => ({
  step: "server",
  envelope: {
    type: "notifications.delivered",
    id: index + 1,
    body: { notification: entry, arrival: "silent", owner_only: false },
  },
}));
