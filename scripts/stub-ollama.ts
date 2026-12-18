/// <reference types="node" />
// A tiny stand-in for Ollama's `/api/chat`, for the Android voice proof.
// The first chat request that offers `notifications.send` (and has no tool
// result yet) is answered with a call of that tool, with the arguments in
// STUB_TOOL_ARGS (JSON). Every other request is answered with a short text.
// STUB_REPLY_ECHO=1 appends "(You said: <the last user message>)" to STUB_REPLY.
// `POST /arm` makes the next such request call the tool again.
//
//   STUB_PORT=11434 STUB_TOOL_ARGS='{"person":"Admin","title":"Hello"}' bun scripts/stub-ollama.ts

// The server reaches it at Ollama's default address, 127.0.0.1:11434.
const port = Number(process.env.STUB_PORT ?? 11434);
const toolArgs = JSON.parse(
  process.env.STUB_TOOL_ARGS ?? '{"person":"admin","title":"Heem proof"}',
);
let armed = 1;

type Message = { role: string; content?: string };
type Tool = { function: { name: string } };

function lines(...objects: unknown[]) {
  return objects.map((object) => `${JSON.stringify(object)}\n`).join("");
}

Bun.serve({
  hostname: "127.0.0.1",
  port,
  async fetch(request) {
    const url = new URL(request.url);
    if (url.pathname === "/arm") {
      armed += 1;
      return new Response("armed\n");
    }
    if (url.pathname !== "/api/chat")
      return new Response("{}", { status: 404 });
    const body = (await request.json()) as {
      messages?: Message[];
      tools?: Tool[];
    };
    const messages = body.messages ?? [];
    const offersTool = (body.tools ?? []).some(
      (tool) => tool.function.name === "notifications.send",
    );
    // A tool result after the person's last words: the call of this turn is done.
    const lastUser = messages
      .map((message) => message.role)
      .lastIndexOf("user");
    const answered = messages
      .slice(lastUser + 1)
      .some((message) => message.role === "tool");
    // The device-control proof: the last thing the person said asks for the
    // settings, or for a window, and the tool is offered (a device that cannot
    // control windows is not offered `control_window`). The window arguments
    // come from STUB_WINDOW_ARGS (JSON), or from the person's words as
    // "window <action> <application name>".
    const offered = (name: string) =>
      (body.tools ?? []).some((tool) => tool.function.name === name);
    const said =
      [...messages].reverse().find((message) => message.role === "user")
        ?.content ?? "";
    let deviceCall: { name: string; arguments: object } | undefined;
    if (!answered) {
      const window = said.match(
        /window (bring_forward|minimize|maximize|close) (\S+)/i,
      );
      if (window && offered("control_window")) {
        deviceCall = {
          name: "control_window",
          arguments: {
            action: window[1].toLowerCase(),
            application_name: window[2],
          },
        };
      } else if (
        /open the settings/i.test(said) &&
        offered("open_device_settings")
      ) {
        deviceCall = { name: "open_device_settings", arguments: {} };
      }
    }
    const callTool = (offersTool && !answered && armed > 0) || !!deviceCall;
    const toolResult = answered
      ? ([...messages].reverse().find((message) => message.role === "tool")
          ?.content ?? "")
      : "";
    console.log(
      `[stub-ollama] chat: ${messages.length} messages, tool offered=${offersTool}, answered=${answered}, calling=${callTool}${deviceCall ? ` (${deviceCall.name})` : ""}, said=${JSON.stringify(said.slice(0, 80))}${answered ? `, tool result=${JSON.stringify(toolResult.slice(0, 200))}` : ""}, tools=${(body.tools ?? []).map((tool) => tool.function.name).join(",")}`,
    );
    const piece = (content: string, extra: object = {}) => ({
      model: "stub",
      created_at: new Date().toISOString(),
      message: { role: "assistant", content, ...extra },
      done: false,
    });
    const end = { ...piece(""), done: true, done_reason: "stop" };
    let text: string;
    if (deviceCall) {
      text = lines(piece("", { tool_calls: [{ function: deviceCall }] }), end);
    } else if (callTool) {
      armed -= 1;
      // The proof gives each attempt its own title, so a notification of an
      // earlier attempt is told apart from this one's.
      const marker = process.env.STUB_TITLE_FILE
        ? (await Bun.file(process.env.STUB_TITLE_FILE).text()).trim()
        : "";
      const call = {
        name: "notifications.send",
        arguments: marker ? { ...toolArgs, title: marker } : toolArgs,
      };
      text = lines(piece("", { tool_calls: [{ function: call }] }), end);
    } else {
      // STUB_REPLY, when set, is the text answer, for example one with reply
      // tags such as "Hello [[smile]] there. [[pause:300]] Done."
      // STUB_REPLY_ECHO=1 ends the reply with the last user message, so each
      // turn has a reply of its own: "... (You said: hello)".
      const lastUser = [...messages]
        .reverse()
        .find((message) => message.role === "user")?.content;
      const reply = process.env.STUB_REPLY
        ? process.env.STUB_REPLY_ECHO
          ? `${process.env.STUB_REPLY} (You said: ${(lastUser ?? "").trim()})`
          : process.env.STUB_REPLY
        : undefined;
      if (process.env.STUB_REPLY_ECHO)
        console.log(`[stub-ollama] last user message: ${lastUser}`);
      text = reply
        ? lines(piece(reply), end)
        : lines(piece("Done. "), piece("I sent it."), end);
    }
    return new Response(text, {
      headers: { "content-type": "application/x-ndjson" },
    });
  },
});
console.log(`[stub-ollama] listening on 127.0.0.1:${port}`);
