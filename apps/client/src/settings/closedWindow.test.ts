import type { ResetState } from "@heem/screens";
import { expect, test, vi } from "vitest";
import { closedWindow } from "./closedWindow";

function setUp(state: ResetState) {
  const listeners = new Set<() => void>();
  const window = { close: vi.fn(), show: vi.fn() };
  const { close } = closedWindow(
    {
      getSnapshot: () => state,
      subscribe: (listener) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
    },
    window,
  );
  const become = (next: ResetState) => {
    state = next;
    for (const listener of [...listeners]) listener();
  };
  return { window, close, become };
}

const noAnswer = { kind: "sign_out", failure: "no_answer" } as const;

test("closed while the sign-out waits, the window comes back when home refuses", () => {
  const { window, close, become } = setUp({
    waiting: "sign_out",
    failed: noAnswer,
  });
  close();
  expect(window.close).toHaveBeenCalledWith(true);

  become({ working: "sign_out" });
  expect(window.show).not.toHaveBeenCalled();
  become({ failed: { kind: "sign_out", failure: "confirmation_needed" } });
  expect(window.show).toHaveBeenCalledOnce();
  become({ failed: { kind: "sign_out", failure: "could_not_begin" } });
  expect(window.show).toHaveBeenCalledOnce();
});

test("the failure the person saw does not bring it back", () => {
  const { window, close, become } = setUp({
    waiting: "sign_out",
    failed: noAnswer,
  });
  close();
  become({ failed: noAnswer });
  become({});
  expect(window.show).not.toHaveBeenCalled();
});

test("with nothing left to finish it closes for good, and while it works it stays", () => {
  const idle = setUp({});
  idle.close();
  expect(idle.window.close).toHaveBeenCalledWith(false);

  const working = setUp({ working: "reset" });
  working.close();
  expect(working.window.close).not.toHaveBeenCalled();
});
