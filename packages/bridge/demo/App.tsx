import {
  type Bridge,
  type Envelope,
  referenceConversation,
} from "@heem/bridge";
import { createMockBridge } from "@heem/bridge/mock";
import { createTauriBridge } from "@heem/bridge/tauri";
import { createWorkerBridge } from "@heem/bridge/worker";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

type Adapter = "tauri" | "worker" | "mock";

interface Row {
  direction: "sent" | "received";
  type: string;
  id: number;
  re?: number;
}

function pickAdapter(): Adapter {
  if (new URLSearchParams(window.location.search).has("mock")) return "mock";
  return "__TAURI_INTERNALS__" in window ? "tauri" : "worker";
}

function createBridge(adapter: Adapter): Bridge {
  if (adapter === "mock") return createMockBridge();
  if (adapter === "tauri") return createTauriBridge();
  return createWorkerBridge(
    new Worker(new URL("../src/worker-entry.ts", import.meta.url), {
      type: "module",
    }),
    "web_app",
  );
}

/** Tell the script that started the page what came back. */
async function report(adapter: Adapter, text: string) {
  if (adapter === "tauri") {
    await invoke("demo_report", { text });
    return;
  }
  try {
    await fetch("/__report", { method: "POST", body: text });
  } catch {
    // Plain `vite dev` has no report endpoint. The page still works.
  }
}

export function App() {
  const adapter = useRef(pickAdapter()).current;
  const bridgeRef = useRef<Bridge | undefined>(undefined);
  const [rows, setRows] = useState<Row[]>([]);
  const [status, setStatus] = useState("starting");

  const add = (row: Row) => setRows((old) => [...old, row]);

  useEffect(() => {
    const bridge = createBridge(adapter);
    bridgeRef.current = bridge;
    const stop = bridge.subscribe((e: Envelope) =>
      add({ direction: "received", type: e.type, id: e.id, re: e.re }),
    );

    const run = async () => {
      if (adapter === "mock") {
        // The page plays the device: every device message of the conversation.
        for (const step of referenceConversation) {
          if (step.step !== "device") continue;
          const { type, body } = step.envelope;
          const id = bridge.send(type as never, body as never);
          add({ direction: "sent", type, id });
          await new Promise((resolve) => setTimeout(resolve, 0));
        }
        setStatus("conversation played");
        return;
      }
      const id = bridge.send("health.ping", {});
      add({ direction: "sent", type: "health.ping", id });
      const pong = await new Promise<Envelope>((resolve) => {
        const off = bridge.subscribe((e) => {
          if (e.re === id) {
            off();
            resolve(e);
          }
        });
      });
      setStatus(`got ${pong.type}`);
      // After the first pong the page reloads itself once, then pings again.
      if (!sessionStorage.getItem("heem-demo-reloaded")) {
        sessionStorage.setItem("heem-demo-reloaded", "1");
        window.location.reload();
        return;
      }
      await report(adapter, JSON.stringify({ ping: id, pong, reloaded: true }));
    };
    run().catch((error) => setStatus(`failed: ${String(error)}`));

    return () => {
      stop();
      bridge.close();
    };
  }, [adapter]);

  const ping = () => {
    const bridge = bridgeRef.current;
    if (!bridge) return;
    const id = bridge.send("health.ping", {});
    add({ direction: "sent", type: "health.ping", id });
  };

  return (
    <main>
      <h1>Heem bridge demo</h1>
      <p>
        Adapter: <strong id="adapter">{adapter}</strong> · Status:{" "}
        <span id="status">{status}</span>
      </p>
      <button type="button" onClick={ping}>
        Send ping
      </button>
      <ol id="log">
        {rows.map((row, i) => (
          // The list only grows, so the position is a stable key.
          <li key={i}>
            {row.direction} {row.type} id={row.id}
            {row.re !== undefined ? ` re=${row.re}` : ""}
          </li>
        ))}
      </ol>
    </main>
  );
}
