import { createBridge, referenceConversation } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  applyVoiceText,
  assignedAssistant,
  type ConversationLine,
  connectServer,
  sendTyped,
  watchAssignedAssistant,
} from "./chat/conversation";
import { createFakeCoreTransport } from "./fakeCore";
import { fakePlatform } from "./platform/platform.fake";
import { pair, register, requestCode, sendCode } from "./setup/pairing";

function openFakeBridge() {
  return createBridge(createFakeCoreTransport(referenceConversation));
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const device = fakePlatform();

test("the fake core goes from the code to the reply", async () => {
  const bridge = openFakeBridge();
  let lines: ConversationLine[] = [];
  bridge.on("voice.text", (body) => {
    lines = applyVoiceText(lines, body);
  });

  await requestCode(bridge, "alex@example.com");
  const granted = await pair(bridge, device, {
    email: "alex@example.com",
    code: "123456",
    deviceName: "Desk",
  });
  expect(granted.credential).toBe("credential-1");

  sendTyped(bridge, "Add eggs to the shopping list");
  await wait(20);
  expect(lines).toEqual([
    {
      line: 1,
      from: "typed",
      text: "Add eggs to the shopping list",
      done: true,
    },
    {
      line: 2,
      from: "assistant",
      text: "I've added eggs to Shopping.",
      done: true,
    },
  ]);
});

test("a wrong code is refused with its reason", async () => {
  const bridge = openFakeBridge();
  await requestCode(bridge, "alex@example.com");
  await expect(
    sendCode(bridge, { email: "alex@example.com", code: "111111" }),
  ).rejects.toThrow("That code is wrong.");
});

test("a household device waits and is not granted", async () => {
  const bridge = openFakeBridge();
  await requestCode(bridge, "alex@example.com");
  await sendCode(bridge, { email: "alex@example.com", code: "123456" });
  const registered = await register(bridge, device, {
    kind: "household",
    deviceName: "Hall",
  });
  expect(registered.state).toBe("waiting");
});

test("a server switch clears the assistant and takes the new one", async () => {
  let push: (type: string, body: unknown) => void = () => {};
  let id = 0;
  const bridge = createBridge({
    post() {},
    start(receive) {
      push = (type, body) => {
        id += 1;
        receive(JSON.stringify({ type, id, body }));
      };
    },
    close() {},
  });
  watchAssignedAssistant(bridge);
  const assign = (assistant: string) =>
    push("assistants.assigned", {
      assistants: [{ assistant, name: "N", wake_phrases: [] }],
    });
  const welcome = {
    version: { major: 1, minor: 0 },
    server_version: "0.1.0",
    household_name: "Home",
  };

  push("session.welcome", welcome);
  assign("a");
  await wait(5);
  expect(assignedAssistant(bridge)).toBe("a");

  connectServer(bridge, { address: "b.example" });
  expect(assignedAssistant(bridge)).toBeUndefined();
  assign("a-late"); // still the old server: ignored
  await wait(5);
  expect(assignedAssistant(bridge)).toBeUndefined();

  push("session.welcome", welcome);
  assign("b");
  await wait(5);
  expect(assignedAssistant(bridge)).toBe("b");
});

test("typed text is echoed as it was typed", async () => {
  const bridge = openFakeBridge();
  let lines: ConversationLine[] = [];
  bridge.on("voice.text", (body) => {
    lines = applyVoiceText(lines, body);
  });
  sendTyped(bridge, "Hello");
  await wait(20);
  expect(lines[0]?.text).toBe("Hello");
});
