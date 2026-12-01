import { type Bridge, createBridge, type Transport } from "./bridge";
import type { Envelope, Step } from "./types/protocol";
import { referenceConversation } from "./types/reference-conversation";

export interface MockBridge extends Bridge {
  /** Deliver every remaining server message, without waiting for the page. */
  play(): void;
}

/** Replays a recorded conversation. The page plays the device. */
export function createMockBridge(options?: { steps?: Step[] }): MockBridge {
  const steps = options?.steps ?? referenceConversation;
  let cursor = 0;
  let receive: ((text: string) => void) | undefined;

  // Recorded device id -> the id the page really used. Recorded ids restart
  // at every reconnect, so the map does too.
  const liveIds = new Map<number, number>();

  // Deliver a recorded server envelope. A `re` that points at a device message
  // the page never sent is dropped, so it cannot answer another request.
  const deliver = (envelope: Envelope) => {
    let out = envelope;
    if (envelope.re !== undefined) {
      const live = liveIds.get(envelope.re);
      if (live !== undefined) {
        out = { ...envelope, re: live };
      } else {
        const { re: _re, ...rest } = envelope;
        out = rest;
      }
    }
    const text = JSON.stringify(out);
    queueMicrotask(() => receive?.(text));
  };

  // Go over one recorded step that is not a device step.
  const pass = (step: Step | undefined) => {
    if (step?.step === "server") deliver(step.envelope);
    else if (step?.step === "reconnected") liveIds.clear();
  };

  const transport: Transport = {
    start(r) {
      receive = r;
    },
    post(text) {
      const sent = JSON.parse(text) as Envelope;
      let matched = -1;
      for (let i = cursor; i < steps.length; i++) {
        const step = steps[i];
        if (step?.step === "device" && step.envelope.type === sent.type) {
          matched = i;
          break;
        }
      }
      if (matched < 0) return;
      const recordedId = (steps[matched] as { envelope: Envelope }).envelope.id;
      // Servers before the match go out as recorded.
      for (let i = cursor; i < matched; i++) pass(steps[i]);
      liveIds.set(recordedId, sent.id);
      // Servers after it, up to the next device step.
      let i = matched + 1;
      for (; i < steps.length && steps[i]?.step !== "device"; i++) {
        pass(steps[i]);
      }
      cursor = i;
    },
    close() {
      receive = undefined;
    },
  };

  const bridge = createBridge(transport);
  return {
    ...bridge,
    play() {
      for (; cursor < steps.length; cursor++) pass(steps[cursor]);
    },
  };
}
