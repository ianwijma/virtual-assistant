import { expect, test } from "vitest";
import { createFakeAiProvidersApi } from "../ai/api";
import { createFakeSpeechApi } from "../speech/api";
import { createFakeAssistantsApi, LAST_ASSISTANT } from "./api";
import {
  draftProblem,
  isDraftChanged,
  newAssistantDraft,
  withModule,
} from "./assistantDraft";

test("an admin adds an assistant, gives it a module, and changes its provider and voice", async () => {
  const assistants = createFakeAssistantsApi();
  const providers = createFakeAiProvidersApi();
  const speech = createFakeSpeechApi();

  expect((await assistants.list()).map((one) => one.assistantName)).toEqual([
    "Heem",
  ]);

  const draft = withModule(
    {
      ...newAssistantDraft(await providers.list()),
      assistantName: "Juno",
    },
    "timers",
    true,
  );
  expect(isDraftChanged(newAssistantDraft(await providers.list()), draft)).toBe(
    true,
  );
  const added = await assistants.add(draft);
  const afterAdd = await assistants.list();
  expect(afterAdd).toHaveLength(2);
  expect(
    afterAdd.find((one) => one.assistantName === "Juno")?.moduleNames,
  ).toEqual(["timers"]);

  await providers.signIn("claude_code");
  const voices = (await speech.settings()).textToSpeech;
  expect(voices).toBe("piper");
  await assistants.update({
    ...added,
    providerName: "claude_code",
    voice: "amy",
  });
  const juno = (await assistants.list()).find(
    (one) => one.assistantName === "Juno",
  );
  expect(juno?.providerName).toBe("claude_code");
  expect(juno?.voice).toBe("amy");
  expect(juno?.moduleNames).toEqual(["timers"]);
});

test("the last assistant cannot be removed, and a blank name is a problem", async () => {
  const assistants = createFakeAssistantsApi();
  const [only] = await assistants.list();
  await expect(assistants.remove(only.assistantId)).rejects.toThrow(
    LAST_ASSISTANT,
  );
  const draft = newAssistantDraft([]);
  expect(draft.providerName).toBeNull();
  expect(draftProblem(draft)).toBe("Give the assistant a name.");
  expect(draftProblem({ ...draft, assistantName: "Juno" })).toBeUndefined();
});
