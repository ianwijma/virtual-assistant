import { createBridge, type Envelope } from "@heem/bridge";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createOwnServer, RECONNECT_WAIT_MS } from "./ownServer";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

function onServer() {
  let receive: (text: string) => void = () => {};
  const sent: Envelope[] = [];
  const server = createOwnServer(
    createBridge({
      start: (listener) => {
        receive = listener;
      },
      post: (text) => {
        sent.push(JSON.parse(text));
      },
      close: () => {},
    }),
  );
  server.follow();
  const say = (type: string, body: object = {}, re?: number) =>
    receive(JSON.stringify({ type, id: 1, body, re }));
  return { server, say, sentTypes: () => sent.map(({ type }) => type), sent };
}

test("a question fails when its connection is lost, and the next one waits", async () => {
  const { server, say, sentTypes, sent } = onServer();
  const lost = server.bridge.request("signin.invite", { code: "123456" });
  await vi.advanceTimersByTimeAsync(0);
  const why = expect(lost).rejects.toThrow("The connection to the server");
  say("session.connect_failed");
  await why;

  const waits = server.bridge.request("signin.invite", { code: "123456" });
  await vi.advanceTimersByTimeAsync(0);
  // It asks the core not to wait with its next try, and sends nothing yet.
  expect(sentTypes()).toEqual(["signin.invite", "session.retry"]);
  say("session.welcome");
  await vi.advanceTimersByTimeAsync(0);
  expect(await server.connection()).toBe(2);
  say("signin.accepted", {}, sent[2]?.id);
  expect((await waits).type).toBe("signin.accepted");
});

test("a home that stays away is told in one line", async () => {
  const { server, say } = onServer();
  say("session.connect_failed");
  const asked = server.bridge
    .request("signin.email", { email: "ada@example.org" })
    .catch(String);
  await vi.advanceTimersByTimeAsync(RECONNECT_WAIT_MS);
  expect(await asked).toBe(
    "The connection to the server was lost. Try again.",
  );
});
