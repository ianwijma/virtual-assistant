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

  const deliver = (envelope: Envelope) => {
    const text = JSON.stringify(envelope);
    queueMicrotask(() => receive?.(text));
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
      for (let i = cursor; i < matched; i++) {
        const step = steps[i];
        if (step?.step === "server") deliver(step.envelope);
      }
      // Servers after it, up to the next device step.
      let i = matched + 1;
      for (; i < steps.length && steps[i]?.step !== "device"; i++) {
        const step = steps[i];
        if (step?.step !== "server") continue;
        deliver(
          step.envelope.re === recordedId
            ? { ...step.envelope, re: sent.id }
            : step.envelope,
        );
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
      for (; cursor < steps.length; cursor++) {
        const step = steps[cursor];
        if (step?.step === "server") deliver(step.envelope);
      }
    },
  };
}
