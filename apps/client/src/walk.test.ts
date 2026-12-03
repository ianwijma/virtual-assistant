import { createBridge, referenceConversation } from "@heem/bridge";
import { expect, test } from "vitest";
import {
  applyVoiceText,
  type ConversationLine,
  sendTyped,
} from "./chat/conversation";
import { createFakeCoreTransport } from "./fakeCore";
import { pair, register, requestCode, sendCode } from "./setup/pairing";

function openFakeBridge() {
  return createBridge(createFakeCoreTransport(referenceConversation));
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

test("the fake core goes from the code to the reply", async () => {
  const bridge = openFakeBridge();
  let lines: ConversationLine[] = [];
  bridge.on("voice.text", (body) => {
    lines = applyVoiceText(lines, body);
  });

  await requestCode(bridge, "alex@example.com");
  const granted = await pair(bridge, {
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
  const registered = await register(bridge, {
    kind: "household",
    deviceName: "Hall",
    microphone: false,
  });
  expect(registered.state).toBe("waiting");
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
