import type { Bridge } from "@heem/bridge";
import { expect, test } from "vitest";
import { followSession } from "./followSession";

/** What home says to a device that it does not know. */
const unknown = {
  version: { major: 1, minor: 0 },
  server_version: "1",
  household_name: "Home",
};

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
  hear("session.welcome", { ...unknown, device: "d1" });
  // An ordinary loss of home, and a welcome that is broken.
  hear("session.connect_failed", { reason: "gone" });
  hear("session.welcome", {});
  expect(taken).toEqual([]);
  hear("session.welcome", unknown);
  // Once: the set-up gets such welcomes too.
  hear("session.welcome", unknown);
  expect(taken).toEqual(["start again"]);
});

test("a kept sign-in opens the main screens", () => {
  for (const [type, body] of [
    ["session.welcome", { ...unknown, device: "d1" }],
    ["session.page_location", { location: "main" }],
    ["session.page_location", { location: "setup_voice_done" }],
  ] as const) {
    const { taken, hear } = follow("setup");
    hear(type, body);
    expect(taken).toEqual(["main"]);
  }
});

test("the voice step that is left comes before the main screens", () => {
  const { taken, hear } = follow("setup");
  hear("session.page_location", { location: "setup_voice" });
  hear("session.welcome", { ...unknown, device: "d2" });
  expect(taken).toEqual(["voice step"]);
});

test("a removal during the voice step starts the set-up again", () => {
  const afterRestart = follow("setup");
  afterRestart.hear("session.page_location", { location: "setup_voice" });
  afterRestart.hear("session.welcome", unknown);
  expect(afterRestart.taken).toEqual(["voice step", "start again"]);

  // In an ordinary set-up, whose first welcome names no device either.
  const ordinary = follow("setup");
  ordinary.hear("session.welcome", unknown);
  ordinary.hear("signin.granted", { device: "d1" });
  expect(ordinary.taken).toEqual([]);
  ordinary.hear("session.welcome", unknown);
  expect(ordinary.taken).toEqual(["start again"]);
});

test("a main window made again does not get the voice step once more", () => {
  const { taken, hear } = follow("main");
  hear("session.page_location", { location: "setup_voice" });
  expect(taken).toEqual([]);
});
