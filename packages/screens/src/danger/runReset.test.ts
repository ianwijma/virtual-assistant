import type { Bridge, Envelope } from "@heem/bridge";
import { expect, test } from "vitest";
import { type ResetKind, runReset } from "./runReset";

type Server = "done" | "refuses" | "silent" | "drops";

/** A run against a server of one kind; `calls` is what was done, in order. */
function run(
  kind: ResetKind,
  {
    server = "done",
    signedIn = true,
    rustAccepts = true,
  }: { server?: Server; signedIn?: boolean; rustAccepts?: boolean } = {},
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
      if (server === "refuses") return answer("permission.denied");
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
  for (const server of ["silent", "refuses"] as const) {
    const { calls, outcome } = run("reset", { server });
    expect(await outcome).toBeUndefined();
    expect(calls).toEqual(["begin", "devices.revoke", ...cleared]);
  }
  const { calls, outcome } = run("reset", { signedIn: false });
  expect(await outcome).toBeUndefined();
  expect(calls).toEqual(["begin", ...cleared]);
});

test("a sign out while not signed in sends nothing and never begins", async () => {
  const { calls, outcome } = run("sign_out", { signedIn: false });
  expect(await outcome).toBe("home_unreachable");
  expect(calls).toEqual([]);
});

test("a sign out the server refuses clears nothing", async () => {
  const { calls, outcome } = run("sign_out", {
    server: "refuses",
    rustAccepts: false,
  });
  expect(await outcome).toBe("server_refused");
  expect(calls).toEqual(["devices.revoke", "begin"]);
});

test("a sign out goes on when the app's side accepts after a lost connection", async () => {
  const { calls, outcome } = run("sign_out", { server: "drops" });
  expect(await outcome).toBeUndefined();
  expect(calls).toEqual(["devices.revoke", "begin", ...cleared]);
});
