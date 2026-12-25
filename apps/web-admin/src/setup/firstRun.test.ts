import { createBridge, type Envelope } from "@heem/bridge";
import { expect, test } from "vitest";
import { createFakeAssistantInterface } from "./assistants";
import { createFakeServerTransport } from "./fakeServer";
import {
  adminLinkToken,
  confirmCode,
  peopleOf,
  redeemAdminLink,
  requestCode,
  saveAiProvider,
  saveHousehold,
  saveMailAccount,
  saveSpeech,
  waitForSetupNeeded,
} from "./firstRun";

test("the admin link token is read from the address and redeemed", async () => {
  expect(adminLinkToken("?admin_link=abc")).toBe("abc");
  expect(adminLinkToken("?other=1")).toBeUndefined();

  const answering = (type: string) =>
    ({
      request: async () => ({ type, body: {} }),
    }) as unknown as Parameters<typeof redeemAdminLink>[0];
  await redeemAdminLink(answering("signin.accepted"), "abc");
  await expect(
    redeemAdminLink(answering("signin.refused"), "abc"),
  ).rejects.toThrow("run out or was used already");
});

test("continue on the speech step sends setup.speech in the chosen language", async () => {
  const fake = createFakeServerTransport();
  const sentMessages: Envelope[] = [];
  const bridge = createBridge({
    ...fake,
    post(text) {
      sentMessages.push(JSON.parse(text) as Envelope);
      fake.post(text);
    },
  });

  await saveSpeech(bridge, "en");

  const speech = sentMessages.find((sent) => sent.type === "setup.speech");
  expect(speech?.body).toEqual({
    speech_to_text_provider: "local",
    text_to_speech_provider: "local",
    language: "en",
    voice: "en_US-ljspeech-medium",
  });
  bridge.close();
});

test("the household step sends the language of the welcome, and says when it is refused", async () => {
  const sent: unknown[] = [];
  const answering = (type: string, body: unknown) =>
    ({
      request: async (...message: unknown[]) => {
        sent.push(message);
        return { type, body };
      },
    }) as unknown as Parameters<typeof saveHousehold>[0];

  await saveHousehold(answering("setup.saved", {}), "Lovelace", "en");
  expect(sent).toEqual([
    [
      "setup.household",
      { household_name: "Lovelace", interface_language: "en" },
    ],
  ]);
  await expect(
    saveHousehold(
      answering("setup.refused", { reason: "language_not_supported" }),
      "Lovelace",
      "xx",
    ),
  ).rejects.toThrow("does not have this language");
});

test("the first run goes from the welcome to the people page", async () => {
  const bridge = createBridge(createFakeServerTransport());
  const assistants = createFakeAssistantInterface();

  expect(await waitForSetupNeeded(bridge)).toEqual({ mail_account_set: false });
  await saveMailAccount(bridge, {
    host: "mail.example.org",
    port: 465,
    security: "tls",
    username: "heem",
    password: "secret",
    fromAddress: "heem@example.org",
  });
  await requestCode(bridge, "ada@example.org");
  await expect(
    confirmCode(bridge, "ada@example.org", "000000"),
  ).rejects.toThrow("wrong");
  await confirmCode(bridge, "ada@example.org", "123456");
  await saveHousehold(bridge, "Lovelace", "en");
  expect(assistants.made()).toEqual([]);
  // The assistant is made when the AI provider is saved, before the speech step.
  const household = await saveAiProvider(assistants, {
    householdName: "Lovelace",
    adminEmail: "ada@example.org",
    language: "en",
    assistantName: "Heem",
    providerName: "ollama",
    modelName: "llama3",
  });

  expect(assistants.made()).toEqual([household.assistant]);
  expect(household.assistant).toMatchObject({
    assistantName: "Heem",
    language: "en",
    providerName: "ollama",
    modelName: "llama3",
    figure: "butterfly",
    servesGuests: true,
  });
  // A second save with another provider updates the one default assistant.
  const again = await saveAiProvider(assistants, {
    householdName: "Lovelace",
    adminEmail: "ada@example.org",
    language: "en",
    assistantName: "Heem",
    providerName: "openrouter",
    modelName: "m",
  });
  expect(again.assistant.providerName).toBe("openrouter");
  expect(assistants.made()).toHaveLength(1);
  expect(peopleOf(household)).toEqual([
    {
      name: "ada",
      email: "ada@example.org",
      role: "Admin",
      assistantName: "Heem",
    },
  ]);
  bridge.close();
});
