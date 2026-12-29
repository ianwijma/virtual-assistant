import type { OwnRemovalAnswer } from "@heem/bridge/saved-copy-worker";
import type { ResetKind } from "@heem/screens";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createResetRules, SIGN_IN_WAIT_MS } from "./resetRules";

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

function rulesOf(isHousehold: boolean) {
  const note = vi.fn();
  const retryConnection = vi.fn();
  const rules = createResetRules({
    isHousehold: () => isHousehold,
    retryConnection,
    note,
  });
  /** Gives "noted", or the kind of the refusal. */
  const begin = (kind: ResetKind, options?: { needsAnswer: boolean }) =>
    rules.begin(kind, options).then(
      () => "noted",
      (refusal) => refusal.kind as string,
    );
  return { ...rules, begin, note, retryConnection };
}

test.each<[OwnRemovalAnswer, signOut: string, reset: string]>([
  ["unanswered", "other", "noted"],
  ["removed", "noted", "noted"],
  ["refused", "noted", "noted"],
  ["confirmation_needed", "confirmation_needed", "confirmation_needed"],
])("home answered %s: what may begin", async (answer, signOut, reset) => {
  for (const [kind, expected] of [
    ["sign_out", signOut],
    ["reset", reset],
  ] as const) {
    const { onSignedIn, onOwnRemoval, begin, note } = rulesOf(false);
    onSignedIn();
    onOwnRemoval(answer);
    expect(await begin(kind)).toBe(expected);
    expect(note).toHaveBeenCalledTimes(expected === "noted" ? 1 : 0);
  }
});

test("an answer outlives its connection, but not that an admin has to confirm", async () => {
  const removed = rulesOf(false);
  removed.onSignedIn();
  removed.onOwnRemoval("removed");
  removed.onNoConnection();
  expect(await removed.begin("sign_out")).toBe("noted");
  // After a clearing that failed, also once the core is closed.
  removed.stop();
  expect(await removed.begin("sign_out")).toBe("noted");
  expect(removed.note).toHaveBeenCalledOnce();

  const needed = rulesOf(false);
  needed.onSignedIn();
  needed.onOwnRemoval("confirmation_needed");
  needed.onNoConnection();
  expect(await needed.begin("reset")).toBe("noted");
});

test("a reset that goes on because of a yes needs that yes", async () => {
  const { begin, onOwnRemoval } = rulesOf(true);
  expect(await begin("reset", { needsAnswer: true })).toBe("other");
  onOwnRemoval("removed");
  expect(await begin("reset", { needsAnswer: true })).toBe("noted");
});

test("a household browser that is signed in waits for home's answer", async () => {
  const { begin, onSignedIn, onOwnRemoval } = rulesOf(true);
  onSignedIn();
  expect(await begin("reset")).toBe("other");
  onOwnRemoval("refused");
  expect(await begin("reset")).toBe("noted");
});

test("a household browser without a session has home tried first", async () => {
  const inReach = rulesOf(true);
  const asked = inReach.begin("reset");
  expect(inReach.retryConnection).toHaveBeenCalledOnce();
  // An attempt from before the press failed: the next one counts.
  inReach.onNoConnection();
  expect(inReach.retryConnection).toHaveBeenCalledTimes(2);
  inReach.onSignedIn();
  expect(await asked).toBe("confirmation_needed");
  expect(inReach.note).not.toHaveBeenCalled();

  const outOfReach = rulesOf(true);
  const failing = outOfReach.begin("reset");
  outOfReach.onNoConnection();
  outOfReach.onNoConnection();
  expect(await failing).toBe("noted");

  const silent = rulesOf(true);
  const waiting = silent.begin("reset");
  await vi.advanceTimersByTimeAsync(SIGN_IN_WAIT_MS - 1);
  expect(silent.note).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(await waiting).toBe("noted");

  // The tab lost its place meanwhile.
  const stopped = rulesOf(true);
  const left = stopped.begin("reset");
  stopped.stop();
  expect(await left).toBe("other");
  expect(stopped.note).not.toHaveBeenCalled();
});
