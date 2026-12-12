import { describe, expect, it, vi } from "vitest";
import { createBridge, type Transport } from "./bridge";
import { createMockBridge } from "./mock";
import type { Envelope, Messages } from "./types/protocol";
import { referenceConversation } from "./types/reference-conversation";

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

const serverEnvelopes = referenceConversation.flatMap((s) =>
  s.step === "server" ? [s.envelope] : [],
);

describe("mock bridge", () => {
  it("replays the reference conversation", async () => {
    const bridge = createMockBridge();
    const received: Envelope[] = [];
    bridge.subscribe((e) => received.push(e));
    const idMap = new Map<number, number>();
    // Recorded ids restart after a reconnect, so the map is updated as we go.
    const expectedRe: (number | undefined)[] = [];
    for (const step of referenceConversation) {
      if (step.step === "server") {
        const re = step.envelope.re;
        expectedRe.push(re === undefined ? undefined : idMap.get(re));
      }
      if (step.step !== "device") continue;
      const id = bridge.send(
        step.envelope.type as keyof Messages,
        step.envelope.body as never,
      );
      idMap.set(step.envelope.id, id);
      await flush();
    }
    expect(received.map((e) => [e.type, e.body])).toEqual(
      serverEnvelopes.map((e) => [e.type, e.body]),
    );
    expect(received.map((e) => e.re)).toEqual(expectedRe);
  });

  it("play() delivers every server envelope in order", async () => {
    const bridge = createMockBridge();
    const received: Envelope[] = [];
    bridge.subscribe((e) => received.push(e));
    bridge.play();
    await flush();
    // Nothing was sent, so no `re` points at a live request.
    expect(received).toEqual(
      serverEnvelopes.map(({ re: _re, ...rest }) => rest),
    );
  });

  it("does not answer a request with a step the page never sent", async () => {
    const bridge = createMockBridge();
    const answer = await bridge.request(
      "health.ping" as keyof Messages,
      {} as never,
    );
    expect(answer.type).toBe("health.pong");
  });
});

describe("createBridge", () => {
  it("answers a request and ignores text that is not an envelope", async () => {
    let receive: (text: string) => void = () => {};
    const transport: Transport = {
      start: (r) => {
        receive = r;
      },
      post: (text) => {
        const sent = JSON.parse(text) as Envelope;
        receive("not json");
        receive('{"nope":1}');
        receive(
          JSON.stringify({
            type: "health.pong",
            id: 9,
            re: sent.id + 1,
            body: {},
          }),
        );
        receive(
          JSON.stringify({
            type: "health.pong",
            id: 10,
            re: sent.id,
            body: {},
          }),
        );
      },
      close: () => {},
    };
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const bridge = createBridge(transport);
    const answer = await bridge.request(
      "health.ping" as keyof Messages,
      {} as never,
    );
    expect(answer.id).toBe(10);
    expect(warn).toHaveBeenCalledTimes(2);
    warn.mockRestore();
  });

  it("keeps a message that arrives before the first listener", () => {
    const bridge = createBridge({
      start: (receive) =>
        receive(JSON.stringify({ type: "health.pong", id: 1, body: {} })),
      post: () => {},
      close: () => {},
    });
    const got: Envelope[] = [];
    bridge.subscribe((e) => got.push(e));
    expect(got.map((e) => e.id)).toEqual([1]);
  });

  it("does not keep a reply that answered a request", async () => {
    let receive: (text: string) => void = () => {};
    const bridge = createBridge({
      start: (r) => {
        receive = r;
      },
      post: (text) => {
        const { id } = JSON.parse(text) as { id: number };
        receive(
          JSON.stringify({ type: "health.pong", id: 50, re: id, body: {} }),
        );
      },
      close: () => {},
    });
    await bridge.request("health.ping", {});
    const got: Envelope[] = [];
    bridge.subscribe((e) => got.push(e));
    expect(got).toEqual([]);
  });

  it("keeps early messages of other types for a later `on`", () => {
    const bridge = createBridge({
      start: (receive) => {
        receive(JSON.stringify({ type: "health.pong", id: 1, body: {} }));
        receive(JSON.stringify({ type: "voice.closed", id: 2, body: {} }));
      },
      post: () => {},
      close: () => {},
    });
    const got: number[] = [];
    bridge.on("health.pong", (_, e) => got.push(e.id));
    bridge.on("voice.closed", (_, e) => got.push(e.id));
    expect(got).toEqual([1, 2]);
  });

  it("rejects the request whose text the other side refused", async () => {
    let rejected: (text: string, error: unknown) => void = () => {};
    const bridge = createBridge({
      start: (_receive, _fail, r) => {
        rejected = r;
      },
      post: (text) => rejected(text, new Error("refused")),
      close: () => {},
    });
    await expect(
      bridge.request("health.ping" as keyof Messages, {} as never),
    ).rejects.toThrow("refused");
  });

  it("rejects a request when the post fails or the bridge closes", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const failing = createBridge({
      start: () => {},
      post: () => Promise.reject(new Error("no way")),
      close: () => {},
    });
    await expect(
      failing.request("health.ping" as keyof Messages, {} as never),
    ).rejects.toThrow("no way");

    const silent = createBridge({
      start: () => {},
      post: () => {},
      close: () => {},
    });
    const waiting = silent.request(
      "health.ping" as keyof Messages,
      {} as never,
    );
    silent.close();
    await expect(waiting).rejects.toThrow("bridge closed");
    await expect(
      silent.request("health.ping" as keyof Messages, {} as never),
    ).rejects.toThrow("bridge closed");
    error.mockRestore();
  });
});
