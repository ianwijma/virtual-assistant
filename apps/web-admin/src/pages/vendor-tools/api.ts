// The calls of the AI tools page: the vendors' tools, Claude Code and Codex.
// `createServerVendorToolsApi` speaks to the real server; the fake serves
// tests and the dev mock.

import type {
  Bridge,
  Envelope,
  Messages,
  VendorToolName,
  VendorToolState,
} from "@heem/bridge";

export type VendorToolsApi = {
  /** The state of every tool. */
  list(): Promise<VendorToolState[]>;
  install(toolName: VendorToolName): Promise<VendorToolState>;
  update(toolName: VendorToolName): Promise<VendorToolState>;
  signIn(toolName: VendorToolName): Promise<VendorToolState>;
  sendCode(
    toolName: VendorToolName,
    signInAttemptId: string,
    pastedCode: string,
  ): Promise<VendorToolState>;
  cancelSignIn(
    toolName: VendorToolName,
    signInAttemptId: string,
  ): Promise<VendorToolState>;
  /** Every state the server pushes as an install or a sign-in moves on. Gives a function that stops it. */
  onStateChanged(listener: (state: VendorToolState) => void): () => void;
  /**
   * The connection was lost ("lost": a request on its way gets no answer) or
   * is back ("back": the server welcomed the page again). Gives a function
   * that stops it.
   */
  onConnection(listener: (event: "lost" | "back") => void): () => void;
};

/** The name the admin reads for each tool. */
export const TOOL_TITLES: Record<VendorToolName, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
};

/** One line for an answer that is not a tool's state. */
function refusal(answer: Envelope): Error {
  if (answer.type === "permission.denied") {
    return new Error("Only an admin may manage the AI tools.");
  }
  if (answer.type === "vendor_tools.refused") {
    return new Error((answer.body as Messages["vendor_tools.refused"]).reason);
  }
  return new Error("The server did not answer as expected.");
}

/** The vendors' tools on the real server. Rejects with the server's words when it refuses. */
export function createServerVendorToolsApi(bridge: Bridge): VendorToolsApi {
  const step = async <T extends keyof Messages>(
    type: T,
    body: Messages[T],
  ): Promise<VendorToolState> => {
    const answer = await bridge.request(type, body);
    if (answer.type !== "vendor_tools.state") throw refusal(answer);
    return (answer.body as Messages["vendor_tools.state"]).state;
  };
  return {
    async list() {
      const answer = await bridge.request("vendor_tools.list", {});
      if (answer.type !== "vendor_tools.states") throw refusal(answer);
      return (answer.body as Messages["vendor_tools.states"]).tools;
    },
    install: (toolName) =>
      step("vendor_tools.install", { tool_name: toolName }),
    update: (toolName) => step("vendor_tools.update", { tool_name: toolName }),
    signIn: (toolName) => step("vendor_tools.sign_in", { tool_name: toolName }),
    sendCode: (toolName, signInAttemptId, pastedCode) =>
      step("vendor_tools.sign_in_code", {
        tool_name: toolName,
        sign_in_attempt_id: signInAttemptId,
        pasted_code: pastedCode,
      }),
    cancelSignIn: (toolName, signInAttemptId) =>
      step("vendor_tools.sign_in_cancel", {
        tool_name: toolName,
        sign_in_attempt_id: signInAttemptId,
      }),
    onStateChanged: (listener) =>
      bridge.on("vendor_tools.state", (body) => listener(body.state)),
    onConnection(listener) {
      // A message kept from before is handed over inside `on`: not a new event.
      let armed = false;
      const stopLost = bridge.on("session.connect_failed", () => {
        if (armed) listener("lost");
      });
      const stopBack = bridge.on("session.welcome", () => {
        if (armed) listener("back");
      });
      armed = true;
      return () => {
        stopLost();
        stopBack();
      };
    },
  };
}

/** Both tools in memory, not installed. An install finishes at once; a sign-in waits for a code. */
export function createFakeVendorToolsApi(): VendorToolsApi {
  const tools: VendorToolState[] = [
    {
      tool_name: "claude_code",
      // The words of the design, as the server sends them.
      sign_in_warning: {
        warning_text:
          "Shared household use of a Claude subscription can lead to the vendor closing the account. Anthropic's terms do not allow another application to offer the sign-in of a Claude plan or to send requests through it.",
        documentation_link:
          "https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use",
      },
      fixed_version: "2.0.0",
      installed_version: null,
      install: { type: "not_installed" },
      sign_in: { type: "unknown" },
    },
    {
      tool_name: "codex",
      sign_in_warning: {
        warning_text:
          'Codex\'s documentation says sign-in through the app-server "has never been permitted for commercial or hosted services". Shared household use can also lead to the vendor closing the account.',
        documentation_link: null,
      },
      fixed_version: "0.174.0",
      installed_version: null,
      install: { type: "not_installed" },
      sign_in: { type: "unknown" },
    },
  ];
  const listeners = new Set<(state: VendorToolState) => void>();
  const change = (
    toolName: VendorToolName,
    changed: Partial<VendorToolState>,
  ) => {
    const place = tools.findIndex((one) => one.tool_name === toolName);
    const state = { ...tools[place], ...changed } as VendorToolState;
    tools[place] = state;
    for (const listener of listeners) listener(state);
    return state;
  };
  const installed = (toolName: VendorToolName) =>
    change(toolName, {
      installed_version: tools.find((one) => one.tool_name === toolName)
        ?.fixed_version,
      install: { type: "installed" },
      sign_in: { type: "signed_out" },
    });
  return {
    list: async () => tools.map((one) => ({ ...one })),
    install: async (toolName) => installed(toolName),
    update: async (toolName) => installed(toolName),
    signIn: async (toolName) =>
      change(toolName, {
        sign_in: {
          type: "waiting",
          sign_in_attempt_id: "attempt-1",
          link: "https://example.com/sign-in",
          user_code: toolName === "codex" ? "ABCD-1234" : null,
          needs_pasted_code: toolName === "claude_code",
        },
      }),
    sendCode: async (toolName) =>
      change(toolName, { sign_in: { type: "signed_in" } }),
    cancelSignIn: async (toolName) =>
      change(toolName, { sign_in: { type: "signed_out" } }),
    onStateChanged(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    onConnection: () => () => {},
  };
}
