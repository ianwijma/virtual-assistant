import { referenceConversation } from "@heem/bridge";
import { createMockBridge } from "@heem/bridge/mock";
import { expect, test } from "vitest";
import { replaySteps } from "./bridge";
import {
  applyVoiceText,
  type ConversationLine,
  sendTyped,
} from "./chat/conversation";
import { pair, requestCode } from "./setup/pairing";

test("the replayed conversation goes from the code to the reply", async () => {
  const bridge = createMockBridge({
    steps: replaySteps(referenceConversation),
  });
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
  await new Promise((resolve) => setTimeout(resolve, 20));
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
