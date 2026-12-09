// @vitest-environment jsdom
import { ReducedMotionProvider } from "@heem/ui";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, expect, test } from "vitest";
import { createFakeAiProvidersApi } from "../ai/api";
import { createFakeSpeechApi } from "../speech/api";
import { AssistantsSection } from "./AssistantsSection";
import { createFakeAssistantsApi, LAST_ASSISTANT } from "./api";
import { draftProblem, newAssistantDraft } from "./assistantDraft";

afterEach(cleanup);

// jsdom has no matchMedia or ResizeObserver; the components ask for them.
beforeAll(() => {
  window.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.matchMedia = (query: string) =>
    ({
      matches: false,
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

// Done when: against the fakes, an admin adds an assistant, gives it a module,
// and changes its provider and voice, all through the page.
test("an admin adds an assistant, gives it a module, and changes its provider and voice", async () => {
  const assistantsApi = createFakeAssistantsApi();
  const aiProvidersApi = createFakeAiProvidersApi();
  const speechApi = createFakeSpeechApi();
  // Signing in happens on the AI providers page; here it is already done.
  await aiProvidersApi.signIn("claude_code");
  const user = userEvent.setup();

  render(
    <ReducedMotionProvider reduced>
      <AssistantsSection
        assistantsApi={assistantsApi}
        aiProvidersApi={aiProvidersApi}
        speechApi={speechApi}
      />
    </ReducedMotionProvider>,
  );

  // Add an assistant, name it, give it the timers module, save.
  await user.click(
    await screen.findByRole("button", { name: "Add an assistant" }),
  );
  await user.type(
    await screen.findByRole("textbox", { name: /^Name/ }),
    "Juno",
  );
  await user.click(screen.getByRole("switch", { name: "Timers" }));
  await user.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(async () => expect(await assistantsApi.list()).toHaveLength(2));
  let juno = (await assistantsApi.list()).find(
    (one) => one.assistantName === "Juno",
  );
  expect(juno?.moduleNames).toEqual(["timers"]);

  // The new assistant started on Claude (the first provider set up) and the
  // household voice. Change both, save.
  expect(juno?.providerName).toBe("claude_code");
  expect(juno?.voice).toBeNull();
  const provider = await screen.findByRole("combobox", { name: /^Provider/ });
  const voice = screen.getByRole("combobox", { name: /^Voice/ });
  expect(provider.textContent).toContain("Claude");
  expect(voice.textContent).toContain("Household voice");
  await user.click(provider);
  await user.click(await screen.findByRole("option", { name: "OpenRouter" }));
  await user.click(voice);
  await user.click(await screen.findByRole("option", { name: "Amy" }));
  await user.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(async () => {
    juno = (await assistantsApi.list()).find(
      (one) => one.assistantName === "Juno",
    );
    expect(juno?.providerName).toBe("openrouter");
  });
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
