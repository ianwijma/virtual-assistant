import type { Bridge } from "@heem/bridge";
import { expect, test } from "vitest";
import { followSession } from "./followSession";

/** The steps taken, starting on this screen, and a way to hear the core. */
function follow(start: "setup" | "main") {
  const handlers = new Map<string, (body: object) => void>();
  const bridge = {
    on: (type: string, handler: (body: object) => void) => {
      handlers.set(type, handler);
      return () => handlers.delete(type);
    },
  } as unknown as Bridge;
  let screen: string = start;
  const taken: string[] = [];
  followSession(bridge, {
    inSetup: () => screen === "setup",
    toVoiceStep: () => taken.push("voice step"),
    toMain: () => {
      screen = "main";
      taken.push("main");
    },
    startAgain: () => {
      screen = "setup";
      taken.push("start again");
    },
  });
  const hear = (type: string, body: object) => handlers.get(type)?.(body);
  return { taken, hear };
}

test("a welcome that does not name the device goes back to the set-up", () => {
  const { taken, hear } = follow("main");
  hear("session.welcome", { device: "d1" });
  // An ordinary loss of home.
  hear("session.connect_failed", { reason: "gone" });
  expect(taken).toEqual([]);
  hear("session.welcome", {});
  // Once: the set-up gets such welcomes too.
  hear("session.welcome", {});
  expect(taken).toEqual(["start again"]);
});

test("a kept sign-in opens the main screens", () => {
  for (const [type, body] of [
    ["session.welcome", { device: "d1" }],
    ["session.page_location", { location: "main" }],
  ] as const) {
    const { taken, hear } = follow("setup");
    hear(type, body);
    expect(taken).toEqual(["main"]);
  }
});

test("the voice step that is left comes before the main screens", () => {
  const { taken, hear } = follow("setup");
  hear("session.page_location", { location: "setup_voice" });
  hear("session.welcome", { device: "d2" });
  expect(taken).toEqual(["voice step"]);
});

test("a main window made again does not get the voice step once more", () => {
  const { taken, hear } = follow("main");
  hear("session.page_location", { location: "setup_voice" });
  expect(taken).toEqual([]);
});
