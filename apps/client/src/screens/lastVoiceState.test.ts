import type { Bridge, VoiceState } from "@heem/bridge";
import { expect, test } from "vitest";
import { followVoiceState, watchVoiceState } from "./lastVoiceState";

function fakeBridge() {
  const handlers = new Map<string, (body: unknown) => void>();
  const bridge = {
    on: (type: string, handler: (body: unknown) => void) => {
      handlers.set(type, handler);
      return () => handlers.delete(type);
    },
  } as unknown as Bridge;
  const arrive = (type: string, body: unknown = {}) =>
    handlers.get(type)?.(body);
  return { bridge, arrive };
}

test("a figure that loads late hears what the device does, and that it is over", () => {
  const { bridge, arrive } = fakeBridge();
  watchVoiceState(bridge);
  arrive("voice.state", { state: "listening" });

  const heard: VoiceState["state"][] = [];
  const stop = followVoiceState(bridge, ({ state }) => heard.push(state));
  expect(heard).toEqual(["listening"]);

  // Nothing follows the `voice.closed` of End: it means idle by itself.
  arrive("voice.closed");
  arrive("voice.state", { state: "follow_up" });
  arrive("session.connect_failed");
  expect(heard).toEqual(["listening", "idle", "follow_up", "idle"]);

  stop();
  arrive("voice.state", { state: "thinking" });
  expect(heard).toHaveLength(4);
});
