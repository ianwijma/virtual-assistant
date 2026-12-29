// @vitest-environment jsdom

import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { createDraftController } from "../pages/features/useDraft";
import { forgetTyped, keepTyped, keptFormAfter, keptTyped } from "./keptTyped";
import { useTyped, useTypedSecret } from "./useTyped";

// Unmounting and mounting again stands for the browser loading the page again.
afterEach(() => {
  cleanup();
  sessionStorage.clear();
});

test("what was typed is there after the page is loaded again, until it is forgotten", () => {
  const first = renderHook(() => useTyped("setup/household", ""));
  act(() => first.result.current[1]("Lovelace"));
  first.unmount();
  const again = renderHook(() => useTyped("setup/household", ""));
  expect(again.result.current[0]).toBe("Lovelace");
  again.unmount();
  forgetTyped("setup/");
  const later = renderHook(() => useTyped("setup/household", ""));
  expect(later.result.current[0]).toBe("");
});

test("a password is never kept, only that it has to be typed again", () => {
  const first = renderHook(() => useTypedSecret("setup/mail-password"));
  expect(first.result.current.typeAgain).toBe(false);
  act(() => first.result.current.setSecret("abcd efgh"));
  expect(JSON.stringify({ ...sessionStorage })).not.toContain("abcd");
  first.unmount();
  const again = renderHook(() => useTypedSecret("setup/mail-password"));
  expect(again.result.current).toMatchObject({ secret: "", typeAgain: true });
  act(() => again.result.current.setSecret("abcd efgh"));
  expect(again.result.current.typeAgain).toBe(false);
});

test("an address that may hold a password is not kept, the rest of its form is", () => {
  for (const address of [
    "https://ada:hunter2@search.home",
    // On its way to the one above.
    "https://ada:hunter2",
    "ada:hunter2@search.home:8080",
    "https://search.home/?key=hunter2",
  ]) {
    keepTyped("features/live", {
      fields: { searchAddress: address, searchesPerDay: "9" },
    });
    expect(JSON.stringify({ ...sessionStorage })).not.toContain("hunter2");
    expect(keptTyped("features/live")).toEqual({
      fields: { searchesPerDay: "9" },
    });
  }
  // Also half an address, as long as it cannot be half a password.
  for (const address of [
    "",
    "http:/",
    "http://",
    "http://my sear",
    "http://10.0.0.5:11434",
    "http://[fd00::5]:11434/",
    "search.home:8080",
  ]) {
    keepTyped("panel/ai", { address });
    expect(keptTyped("panel/ai")).toEqual({ address });
  }
});

test("the household's address is kept, unless it may hold a password", () => {
  keepTyped("setup/household-address", "https://ada:hunter2@home.example");
  expect(JSON.stringify({ ...sessionStorage })).not.toContain("hunter2");
  for (const address of ["fd00::1", "fd7a:115c:a1e0::5", "home.example"]) {
    keepTyped("setup/household-address", address);
    expect(keptTyped("setup/household-address")).toBe(address);
  }
});

test("a draft that keeps its base is saved against that, and Discard shows what is newest", async () => {
  type Stored = { rules: string[]; phone: string };
  const saves: { draft: Stored; base: Stored }[] = [];
  const open = async (server: Stored) => {
    const controller = createDraftController(
      async () => server,
      async (draft: Stored, base: Stored) => {
        saves.push({ draft, base });
        throw new Error("Changed in another session.");
      },
      "features/routing/ada",
      true,
    );
    await controller.load();
    return controller;
  };
  const first = await open({ rules: ["a"], phone: "old" });
  first.setDraft({ rules: ["a", "mine"], phone: "old" });

  const newest = { rules: ["a", "theirs"], phone: "new" };
  const again = await open(newest);
  await again.save();
  expect(saves).toEqual([
    {
      draft: { rules: ["a", "mine"], phone: "new" },
      base: { rules: ["a"], phone: "new" },
    },
  ]);
  again.discard();
  expect(again.getSnapshot()).toMatchObject({
    saved: newest,
    draft: newest,
    changeCount: 0,
  });
});

test("the unsaved fields of a page's draft come back over what the server holds", async () => {
  const stored = {
    loginName: "ada",
    imapHost: "imap.example.org",
    newAppPassword: "",
  };
  const open = async (server: typeof stored) => {
    const controller = createDraftController(
      async () => server,
      async (draft) => ({ ...draft, newAppPassword: "" }),
      "features/email/m1",
    );
    await controller.load();
    return controller;
  };
  const first = await open(stored);
  first.setDraft({ ...stored, loginName: "ada2", newAppPassword: "abcd" });
  expect(JSON.stringify({ ...sessionStorage })).not.toContain("abcd");
  expect(keptFormAfter("features/email/")).toBe("m1");

  // Someone else changed another field meanwhile: that one is the server's.
  const again = await open({ ...stored, imapHost: "mail.example.org" });
  expect(again.getSnapshot().draft).toEqual({
    loginName: "ada2",
    imapHost: "mail.example.org",
    newAppPassword: "",
  });
  expect(again.getSnapshot().changeCount).toBe(1);
  // The password is asked for again, until it is typed or the rest is saved.
  expect(again.getSnapshot().secretLost).toBe(true);
  await again.save();
  expect(again.getSnapshot().secretLost).toBe(false);
  expect(keptFormAfter("features/email/")).toBeUndefined();
});
