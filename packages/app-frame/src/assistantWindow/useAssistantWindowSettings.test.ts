// @vitest-environment jsdom

import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import {
  type AssistantWindowApi,
  firstAssistantWindowSettings,
} from "./assistantWindowSettings";
import { useAssistantWindowDraft } from "./useAssistantWindowSettings";

test("the desktop's own switch for the start at login is read again, and never undone", async () => {
  let kept = firstAssistantWindowSettings;
  const save = vi.fn<AssistantWindowApi["save"]>(async () => {});
  const api: AssistantWindowApi = {
    read: async () => kept,
    save,
    onChange: (_, onSubscribed) => {
      onSubscribed?.();
      return () => {};
    },
  };
  const { result } = renderHook(() => useAssistantWindowDraft(api));
  await act(async () => {});
  expect(result.current.shown?.startsAtLogin).toBe(true);

  // Switched off in the desktop's settings, unseen: another choice says
  // nothing about it.
  kept = { ...kept, startsAtLogin: false };
  act(() => result.current.change({ wordsInBar: true }));
  await act(async () => void (await result.current.save()));
  expect(save.mock.lastCall?.[1]).toBeUndefined();

  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(result.current.shown?.startsAtLogin).toBe(false);
  act(() => result.current.change({ startsAtLogin: true }));
  await act(async () => void (await result.current.save()));
  expect(save.mock.lastCall?.[1]).toBe(true);
});
