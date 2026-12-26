import type { Bridge, DeviceRefusedChange, Envelope } from "@heem/bridge";
import { act } from "@testing-library/react";

/**
 * A hand-written core for the tests: it keeps an outbox, and home can be
 * stopped and started. `answers` holds what it answers to other requests.
 */
export function fakeCore(
  answers: Record<string, (request: unknown) => unknown> = {},
) {
  const sent: [string, unknown][] = [];
  const listeners = new Map<
    string,
    Set<(body: unknown, envelope: Envelope) => void>
  >();
  const outbox: {
    change_id: string;
    event_kind: string;
    record_key: string;
  }[] = [];
  let refused: DeviceRefusedChange[] = [];
  let upToDateAt: number | undefined;
  let changes = 0;
  const emit = (type: string, body: unknown) => {
    for (const listener of listeners.get(type) ?? []) {
      listener(body, { type, id: 0, body } as Envelope);
    }
  };
  const syncState = () => ({
    copy_up_to_date_at: upToDateAt,
    waiting_changes: [...outbox],
    refused_changes: refused,
  });
  const bridge = {
    send: (type: string, body: unknown) => {
      sent.push([type, body]);
      return sent.length;
    },
    request: async (type: string, body: unknown): Promise<Envelope> => {
      if (type === "device_copy.sync_state_read") {
        sent.push([type, body]);
        emit("device_copy.sync_state", syncState());
        return { type: "device_copy.sync_state", id: 1, body: {} } as Envelope;
      }
      const answer = answers[type];
      if (!answer) return { type: "error", id: 1, body: {} } as Envelope;
      return {
        type: type.replace(/_read$/, ""),
        id: 1,
        body: answer(body),
      } as Envelope;
    },
    on: (type: string, listener: (body: unknown) => void) => {
      const known = listeners.get(type) ?? new Set();
      listeners.set(type, known.add(listener));
      return () => known.delete(listener);
    },
    subscribe: () => () => {},
    close: () => {},
  } as unknown as Bridge;
  return {
    bridge,
    sent,
    /** Home is reached: the welcome of a signed-in device, or of none. */
    start: (device: string | null = "d1") =>
      act(async () => {
        upToDateAt = undefined;
        emit("session.welcome", {
          device: device ?? undefined,
          household_name: "Home",
        });
      }),
    /** Home is lost; the copy was last up to date at `at`. */
    stop: (at?: number) =>
      act(async () => {
        upToDateAt = at;
        emit("session.connect_failed", {});
      }),
    /** A change is kept in the outbox. Gives its id. */
    keep: async (record_key: string, event_kind = "test.changed") => {
      const change_id = `change-${++changes}`;
      await act(async () => {
        outbox.push({ change_id, event_kind, record_key });
        emit("device_copy.sync_state_changed", {});
      });
      return change_id;
    },
    /** The changes the server refused are these now. */
    refuse: (changes: DeviceRefusedChange[]) =>
      act(async () => {
        refused = changes;
        emit("device_copy.sync_state_changed", {});
      }),
    /** The server took a change: it leaves the outbox. */
    push: (change_id: string) =>
      act(async () => {
        outbox.splice(
          outbox.findIndex((change) => change.change_id === change_id),
          1,
        );
        emit("device_copy.sync_state_changed", {});
      }),
  };
}
