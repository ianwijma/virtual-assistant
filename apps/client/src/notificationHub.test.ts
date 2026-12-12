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
});
