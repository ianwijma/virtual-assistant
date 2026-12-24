import type { Bridge, Envelope } from "@heem/bridge";
import { expect, test } from "vitest";
import { type ResetKind, runReset } from "./runReset";

type Server = "done" | "errors" | "needs_admin" | "silent" | "drops";

/** A run against a server of one kind; `calls` is what was done, in order. */
function run(
  kind: ResetKind,
  {
    server = "done",
    signedIn = true,
    rustAccepts = true,
    adminConfirms = false,
  }: {
    server?: Server;
    signedIn?: boolean;
    rustAccepts?: boolean;
    adminConfirms?: boolean;
  } = {},
) {
  const calls: string[] = [];
  let lose = () => {};
  const answer = (type: string): Promise<Envelope> =>
    Promise.resolve({ type, id: 1, body: {} });
  const bridge = {
    request: (type: string) => {
      calls.push(type);
      if (type !== "devices.revoke") return answer("done");
      if (server === "done") return answer("devices.done");
      if (server === "errors") return answer("permission.denied");
      if (server === "needs_admin") return answer("admin_confirmation.needed");
      if (server === "drops") queueMicrotask(() => lose());
      return new Promise<Envelope>(() => {});
    },
    on: (_type: string, listener: () => void) => {
      lose = listener;
      return () => {};
    },
  } as unknown as Bridge;
  const outcome = runReset(kind, {
    bridge,
    deviceId: "device-1",
    signedIn,
    adminConfirms,
    begin: async () => {
      calls.push("begin");
      if (!rustAccepts) throw new Error("refused");
    },
    restart: async () => {
      calls.push("restart");
    },
    waitMs: { removal: 5, forget: 5 },
  });
  return { calls, outcome };
}

const cleared = ["session.forget_sign_in", "restart"];

test("a reset goes on after a time-out, a refusal and while not signed in", async () => {
  for (const server of ["silent", "errors"] as const) {
    const { calls, outcome } = run("reset", { server });
    expect(await outcome).toBeUndefined();
    expect(calls).toEqual(["begin", "devices.revoke", ...cleared]);
  }
  const { calls, outcome } = run("reset", { signedIn: false });
  expect(await outcome).toBeUndefined();
  expect(calls).toEqual(["begin", ...cleared]);
});

test("a sign out without an answer clears nothing", async () => {
  for (const signedIn of [true, false]) {
    const { calls, outcome } = run("sign_out", {
      server: "silent",
      signedIn,
      rustAccepts: false,
    });
    expect(await outcome).toBe("home_unreachable");
    expect(calls).toEqual(signedIn ? ["devices.revoke", "begin"] : ["begin"]);
  }
});

test("a sign out goes on after an error answer", async () => {
  const { calls, outcome } = run("sign_out", { server: "errors" });
  expect(await outcome).toBeUndefined();
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
});

test("both stop when an admin has to confirm", async () => {
  const signOut = run("sign_out", {
    server: "needs_admin",
    rustAccepts: false,
  });
  expect(await signOut.outcome).toBe("confirmation_needed");
  expect(signOut.calls).toEqual(["devices.revoke", "begin"]);
  const reset = run("reset", { server: "needs_admin", adminConfirms: true });
  expect(await reset.outcome).toBe("confirmation_needed");
  expect(reset.calls).toEqual(["devices.revoke"]);
});

test("a sign out goes on when the app's side accepts after a lost connection", async () => {
  const { calls, outcome } = run("sign_out", { server: "drops" });
  expect(await outcome).toBeUndefined();
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
});
