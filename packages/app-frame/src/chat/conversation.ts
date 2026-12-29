import type { Bridge, VoiceText } from "@heem/bridge";

export type ConversationLine = {
  line: number;
  from: VoiceText["from"];
  text: string;
  done: boolean;
};

/** Add the new text to the line with the same number, or start that line. */
export function applyVoiceText(
  lines: ConversationLine[],
  body: VoiceText,
): ConversationLine[] {
  const done = body.done;
  const found = lines.some((line) => line.line === body.line);
  if (!found) {
    return [
      ...lines,
      { line: body.line, from: body.from, text: body.append, done },
    ];
  }
  return lines.map((line) =>
    line.line === body.line
      ? { ...line, text: line.text + body.append, done }
      : line,
  );
}

// The assistant of the reference conversation. The chat screen sends only once
// the server has named one; this id is for tests that send without a server.
const ASSISTANT = "assistant-1";

// The first assistant each bridge was told about.
const assigned = new WeakMap<Bridge, string>();
// Bridges that sent `session.connect` and have not yet seen that session's
// `session.welcome`: an assignment now belongs to the old server.
const switching = new WeakSet<Bridge>();

/**
 * Join a server. The assistant of the earlier server is forgotten, and
 * assignments are ignored until the new session's welcome arrives.
 */
export function connectServer(
  bridge: Bridge,
  body: { address: string; server_key_fingerprint?: string },
) {
  assigned.delete(bridge);
  switching.add(bridge);
  return bridge.send("session.connect", body);
}

/**
 * Take the assistant from the first `assistants.assigned` of the bridge. The
 * choice among several assistants comes later. A new session's welcome clears
 * the old assignment. Returns the stop function.
 */
export function watchAssignedAssistant(bridge: Bridge): () => void {
  const stopWelcome = bridge.on("session.welcome", () => {
    switching.delete(bridge);
    assigned.delete(bridge);
  });
  const stopAssigned = bridge.on("assistants.assigned", (body) => {
    if (switching.has(bridge)) return;
    const first = firstAssistant(body);
    if (first && !assigned.has(bridge)) assigned.set(bridge, first);
  });
  return () => {
    stopWelcome();
    stopAssigned();
  };
}

/** The first non-empty assistant id of an assignment, or none. */
export function firstAssistant(body: {
  assistants: { assistant: string }[];
}): string | undefined {
  const id = body.assistants[0]?.assistant;
  return id === undefined || id === "" ? undefined : id;
}

/** The assistant the server named, or none yet. */
export function assignedAssistant(bridge: Bridge): string | undefined {
  return assigned.get(bridge);
}

/** Send what the person typed to the assistant. */
export function sendTyped(
  bridge: Bridge,
  text: string,
  assistant: string = assigned.get(bridge) ?? ASSISTANT,
) {
  return bridge.send("voice.typed", { assistant, text });
}
