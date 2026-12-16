import { createBridge, type Transport } from "@heem/bridge";
import { expect, it } from "vitest";
import { createNotificationHub } from "./notificationHub";

it("gives an early notification to the shelf and the Overview alike", () => {
  let receive: (text: string) => void = () => {};
  const transport: Transport = {
    post: () => {},
    start: (r) => {
      receive = r;
    },
    close: () => {},
  };
  const hub = createNotificationHub(createBridge(transport));
  const notification = { notification_id: "n1" };
  receive(
    JSON.stringify({
      type: "notifications.delivered",
      id: 1,
      body: { notification },
    }),
  );

  const shelf: unknown[] = [];
  const overview: unknown[] = [];
  hub.feed.onDelivered((d) => shelf.push(d));
  hub.bridge.on("notifications.delivered", (d) => overview.push(d));

  expect(shelf).toHaveLength(1);
  expect(overview).toHaveLength(1);

  // Once confirmed, the confirmation is not kept, and a reader that joins
  // later gets the delivery only as a change: never a second card.
  receive(
    JSON.stringify({
      type: "notifications.delivered",
      id: 2,
      body: { notification: { notification_id: "n2" }, delivery_id: "d2" },
    }),
  );
  receive(
    JSON.stringify({
      type: "notifications.confirmed",
      id: 3,
      body: { delivery_ids: ["d2"] },
    }),
  );
  const late = { delivered: 0, changed: 0, confirmed: 0 };
  hub.feed.onDelivered(() => {
    late.delivered += 1;
  });
  hub.feed.onChanged(() => {
    late.changed += 1;
  });
  hub.feed.onConfirmed(() => {
    late.confirmed += 1;
  });
  expect(late).toEqual({ delivered: 1, changed: 1, confirmed: 0 });
});
