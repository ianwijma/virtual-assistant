import { createBridge, type Envelope } from "@heem/bridge";
import { expect, test, vi } from "vitest";
import { createFakeAssistantInterface } from "./assistants";
import { createFakeServerTransport } from "./fakeServer";
import {
  confirmCode,
  peopleOf,
  redeemAdminLink,
  registerBrowser,
  requestCode,
  saveAiProvider,
  saveAiProviderOnServer,
  saveHousehold,
  saveMailAccount,
  saveSpeech,
  signOut,
  waitForSetupNeeded,
} from "./firstRun";

test("a browser makes its key once and sends the same one again", async () => {
  const stored = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (name: string) => stored.get(name) ?? null,
    setItem: (name: string, value: string) => stored.set(name, value),
  });
  const request = vi.fn(async (_type: string, _body: unknown) => ({
    type: "signin.granted",
    body: { device: "d1" },
  }));
  const bridge = { request } as unknown as Parameters<
    typeof registerBrowser
  >[0];
  await registerBrowser(bridge, "Firefox/1");
  await registerBrowser(bridge, "Firefox/1");
  vi.unstubAllGlobals();

  const [first, second] = request.mock.calls.map(
    (call) => (call[1] as { browser_key?: string }).browser_key,
  );
  expect(first).toMatch(/^[0-9a-f]{64}$/);
  expect(second).toBe(first);
});

test("signing out keeps the device in the list", async () => {
  const request = vi.fn(async (_type: string, _body: unknown) => ({
    type: "devices.done",
    body: {},
  }));
  const bridge = { request, on: () => () => {} } as unknown as Parameters<
    typeof signOut
  >[0];
  await signOut(bridge, "d1");

  expect(request).toHaveBeenCalledWith("devices.revoke", {
    device: "d1",
    keeps_device: true,
  });
});

test("the admin link token is redeemed", async () => {
  const answering = (type: string) =>
    ({
      request: async () => ({ type, body: {} }),
    }) as unknown as Parameters<typeof redeemAdminLink>[0];
  await redeemAdminLink(answering("signin.accepted"), "abc");
  await expect(
    redeemAdminLink(answering("signin.refused"), "abc"),
  ).rejects.toThrow("run out or was used already");
});

test("the AI provider without a household address says to choose it first", async () => {
  const bridge = {
    request: async () => ({
      type: "setup.refused",
      body: { reason: "household_address_missing" },
    }),
  } as unknown as Parameters<typeof saveAiProviderOnServer>[0];
  await expect(
    saveAiProviderOnServer(
      bridge,
      {
        householdName: "Lovelace",
        adminEmail: "ada@example.org",
        language: "en",
        assistantName: "Heem",
        providerName: "ollama",
        modelName: "m",
      },
      "192.168.1.20",
      "",
    ),
  ).rejects.toThrow("Choose the address of your home first");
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

const LOVELACE = {
  name: "Lovelace",
  language: "en",
  timeZone: "Europe/London",
  address: "192.168.1.20",
};

test("the household step sends the language of the welcome", async () => {
  const sent: unknown[] = [];
  const bridge = {
    request: async (...message: unknown[]) => {
      sent.push(message);
      return { type: "setup.saved", body: {} };
    },
  } as unknown as Parameters<typeof saveHousehold>[0];

  await saveHousehold(bridge, LOVELACE);
  expect(sent).toEqual([
    [
      "setup.household",
      {
        household_name: "Lovelace",
        interface_language: "en",
        time_zone: "Europe/London",
        household_address: "192.168.1.20",
      },
    ],
  ]);
});

test("the first run goes from the welcome to the people page", async () => {
  const bridge = createBridge(createFakeServerTransport());
  const assistants = createFakeAssistantInterface();

  expect(await waitForSetupNeeded(bridge)).toEqual({
    mail_account_set: false,
    suggested_household_address: "192.168.1.20",
  });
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
  await saveHousehold(bridge, LOVELACE);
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
