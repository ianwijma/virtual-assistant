// @vitest-environment jsdom

import type { Bridge, Envelope } from "@heem/bridge";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeAll, expect, test } from "vitest";
import { DangerSettings } from "./DangerSettings";
import {
  type BeginRefusal,
  createResetRunner,
  type ResetKind,
} from "./resetRunner";
import { failureWords } from "./words";

type Server = "done" | "errors" | "needs_admin" | "silent" | "drops";

afterEach(cleanup);

/** A runner against a server of one kind; `calls` is what was done, in order. */
function setUp({
  server = "done",
  rustAccepts = true,
  refusal,
}: {
  server?: Server;
  rustAccepts?: boolean;
  refusal?: BeginRefusal;
} = {}) {
  const calls: string[] = [];
  const revoked: unknown[] = [];
  const listeners = new Set<() => void>();
  let reply: (type: string) => void = () => {};
  const envelope = (type: string): Envelope => ({ type, id: 1, body: {} });
  const lose = () => {
    for (const listener of [...listeners]) listener();
  };
  const bridge = {
    request: (type: string, body: unknown) => {
      calls.push(type);
      if (type !== "devices.revoke")
        return Promise.resolve(envelope("session.done"));
      revoked.push(body);
      const answer = new Promise<Envelope>((resolve) => {
        reply = (answered) => resolve(envelope(answered));
      });
      if (server === "done") reply("devices.done");
      if (server === "errors") reply("permission.denied");
      if (server === "needs_admin") reply("admin_confirmation.needed");
      if (server === "drops") queueMicrotask(lose);
      return answer;
    },
    on: (_type: string, listener: () => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  } as unknown as Bridge;
  const runner = createResetRunner({
    bridge,
    begin: async (_kind, options) => {
      calls.push(options?.needsAnswer ? "begin if answered" : "begin");
      if (refusal) throw refusal;
      if (!rustAccepts) throw new Error("refused");
    },
    restart: async () => {
      calls.push("restart");
    },
    waitMs: { removal: 5, forget: 5 },
  });
  const run = async (
    kind: ResetKind,
    { signedIn = true, adminConfirms = false } = {},
  ) => {
    await runner.run(kind, { deviceId: "device-1", signedIn, adminConfirms });
    return runner.getSnapshot().failed?.failure;
  };
  return {
    calls,
    revoked,
    runner,
    run,
    lose,
    answer: (type: string) => reply(type),
  };
}

const cleared = ["session.forget_sign_in", "restart"];
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

test("a reset goes on after a time-out, a refusal and while not signed in", async () => {
  for (const server of ["silent", "errors"] as const) {
    const { calls, run } = setUp({ server });
    expect(await run("reset")).toBeUndefined();
    expect(calls).toEqual(["begin", "devices.revoke", ...cleared]);
  }
  const { calls, run } = setUp();
  expect(await run("reset", { signedIn: false })).toBeUndefined();
  expect(calls).toEqual(["begin", ...cleared]);
});

test("home keeps a person's device in its list, and removes one of the household", async () => {
  for (const kind of ["reset", "sign_out"] as const) {
    const personal = setUp();
    await personal.run(kind);
    expect(personal.revoked).toEqual([
      { device: "device-1", keeps_device: true },
    ]);
    const household = setUp();
    await household.run(kind, { adminConfirms: true });
    expect(household.revoked).toEqual([{ device: "device-1" }]);
  }
});

test("a sign out goes on after an error answer, and not while signed out and refused", async () => {
  const refused = setUp({ server: "errors" });
  expect(await refused.run("sign_out")).toBeUndefined();
  expect(refused.calls).toEqual(["devices.revoke", "begin", ...cleared]);
  const offline = setUp({ rustAccepts: false });
  expect(await offline.run("sign_out", { signedIn: false })).toBe(
    "home_unreachable",
  );
  expect(offline.calls).toEqual(["begin"]);
});

test("both stop when an admin has to confirm", async () => {
  const signOut = setUp({ server: "needs_admin", rustAccepts: false });
  expect(await signOut.run("sign_out")).toBe("confirmation_needed");
  expect(signOut.calls).toEqual(["devices.revoke", "begin"]);
  const reset = setUp({ server: "needs_admin" });
  expect(await reset.run("reset", { adminConfirms: true })).toBe(
    "confirmation_needed",
  );
  expect(reset.calls).toEqual(["devices.revoke"]);
  // Home came back while the app's side waited.
  const reconnected = setUp({
    refusal: { kind: "confirmation_needed", message: "" },
  });
  expect(await reconnected.run("reset", { signedIn: false })).toBe(
    "confirmation_needed",
  );
  expect(reconnected.calls).toEqual(["begin"]);
});

test("pressing again sends nothing new, and a late yes finishes a sign out", async () => {
  const { calls, run, runner, answer } = setUp({ server: "silent" });
  expect(await run("sign_out")).toBe("no_answer");
  expect(await run("sign_out")).toBe("no_answer");
  expect(calls).toEqual(["devices.revoke"]);
  answer("devices.done");
  await settled();
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
  expect(runner.getSnapshot()).toMatchObject({ working: "sign_out" });
});

test("a late error finishes as a prompt one does, a needed confirmation clears nothing", async () => {
  for (const kind of ["sign_out", "reset"] as const) {
    const { calls, run, answer } = setUp({ server: "silent" });
    await run(kind, { adminConfirms: true });
    answer("permission.denied");
    await settled();
    expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
  }
  const tablet = setUp({ server: "silent", rustAccepts: false });
  await tablet.run("reset", { adminConfirms: true });
  tablet.answer("admin_confirmation.needed");
  await settled();
  expect(tablet.calls).toEqual(["devices.revoke"]);
  expect(tablet.runner.getSnapshot().failed?.failure).toBe(
    "confirmation_needed",
  );
});

test("a lost connection ends the open request, and the next press sends a new one", async () => {
  const { calls, run, runner, lose } = setUp({
    server: "silent",
    rustAccepts: false,
  });
  expect(await run("sign_out")).toBe("no_answer");
  lose();
  await settled();
  expect(runner.getSnapshot().failed?.failure).toBe("home_unreachable");
  expect(await run("sign_out")).toBe("no_answer");
  expect(calls).toEqual(["devices.revoke", "begin", "devices.revoke"]);
});

test("a sign out goes on when the app's side accepts after a lost connection", async () => {
  const { calls, run } = setUp({ server: "drops" });
  expect(await run("sign_out")).toBeUndefined();
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
});

test("a reset an admin confirms clears nothing without an answer", async () => {
  const silent = setUp({ server: "silent" });
  expect(await silent.run("reset", { adminConfirms: true })).toBe(
    "no_answer_reset",
  );
  expect(silent.calls).toEqual(["devices.revoke"]);
  // Lost before the answer: the app's side holds no yes.
  const lost = setUp({ server: "drops", rustAccepts: false });
  expect(await lost.run("reset", { adminConfirms: true })).toBe(
    "home_unreachable",
  );
  expect(lost.calls).toEqual(["devices.revoke", "begin if answered"]);
});

test("a reset goes on when the app's side saw the yes before the loss", async () => {
  const { calls, run } = setUp({ server: "drops" });
  expect(await run("reset", { adminConfirms: true })).toBeUndefined();
  expect(calls).toEqual(["devices.revoke", "begin if answered", ...cleared]);
});

// jsdom has no matchMedia; the rows ask for it.
beforeAll(() => {
  window.matchMedia = () =>
    ({
      matches: false,
      addEventListener: () => {},
      removeEventListener: () => {},
    }) as unknown as MediaQueryList;
});

test("Keep closes the row, which says what goes on until the answer comes", async () => {
  const { calls, run, runner, answer } = setUp({ server: "silent" });
  await run("sign_out");
  render(<DangerSettings runner={runner} signedIn />);
  fireEvent.click(screen.getByRole("button", { name: "Keep" }));
  expect(screen.queryByRole("button", { name: "Keep" })).toBeNull();
  expect(screen.getByText(failureWords.no_answer)).toBeTruthy();

  await act(async () => {
    answer("devices.done");
    await settled();
  });
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
  expect(screen.queryByText(failureWords.no_answer)).toBeNull();
});

test("a failure is still there when the section is mounted again", async () => {
  const { run, runner } = setUp({ server: "silent" });
  const section = <DangerSettings runner={runner} signedIn />;
  const first = render(section);
  first.unmount();
  await run("sign_out");
  render(section).unmount();
  render(section);
  expect(screen.getByText(failureWords.no_answer)).toBeTruthy();
});
