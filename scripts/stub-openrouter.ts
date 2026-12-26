/// <reference types="node" />
// A stand-in for OpenRouter's `chat/completions`, for the composed cards drive.
// It plays recorded replies as server-sent events in small pieces, chosen by
// what the person typed (the last user message):
//
//   "... card with inputs ..."  a card with inputs and a Save button: first
//                               with a mistake, and after the server's refusal
//                               right
//   "... card with a link ..."  a card with a button that opens a page
//   "... play the test track ..."  `media.find`, then a media player card made
//                               from what it found
//                               (scripts/stub-openrouter-media-card.ts)
//   "... play the test video ..."  the same for a YouTube video; this server
//                               also stands in for YouTube's search
//   "... open the settings ..."   `open_device_settings`, then words
//   "... set the joined alarm ..."  `timers.set_alarm`, two hours ahead, then
//                               words
//   a card's answer             the entered values, repeated
//   anything else               "You said: ..."
//
// A tool the request does not offer is not called; the reply says so.
// Every request's body is added to STUB_REQUESTS_FILE, one JSON line each. The
// headers, and so the API key, are not written.
//
//   STUB_PORT=18434 STUB_REQUESTS_FILE=requests.jsonl bun scripts/stub-openrouter.ts
//
// The server is pointed here with HEEM_TEST_OPENROUTER_URL (debug builds only).
import { appendFileSync } from "node:fs";
import { mediaPlayerCard } from "./stub-openrouter-media-card";
import { otherCard } from "./stub-openrouter-other-cards";

const port = Number(process.env.STUB_PORT ?? 18434);
const requestsFile = process.env.STUB_REQUESTS_FILE;

/** The size of one piece, and the pause after it. */
const PIECE_CHARACTERS = 7;
const PIECE_PAUSE_MS = 10;

const VIDEO_ID = "aqz-KE-bpKQ";

const SHOW_TOOL = "screen__show";
const FIND_TOOL = "media__find";
const SETTINGS_TOOL = "open_device_settings";
const ALARM_TOOL = "timers__set_alarm";

/** The mistake: `Text` takes words, not a number. */
const WRONG_CARD = `root = Column([name, ok])
name = TextField("Your name", $/form/name)
ok = Button(okText, Event("save", {name: $/form/name}))
okText = Text(5)
$/form/name = ""
`;

const RIGHT_CARD = `root = Column([title, name, updates, count, size, ok])
title = Text("A few details")
name = TextField("Your name", $/form/name)
updates = CheckBox("Keep me posted", $/form/updates)
count = Slider(10, $/form/count, "How many")
size = Segmented("Size", [{label: "Small", value: "small"}, {label: "Large", value: "large"}], $/form/size)
ok = Button(okText, Event("save", {name: $/form/name}))
okText = Text("Save")
$/form/name = ""
$/form/updates = false
$/form/count = 2
$/form/size = "small"
`;

/** A button that opens a page on the device; the drive checks the address. */
const LINK_CARD = `root = Column([title, link])
title = Text("A page to read")
link = Button(linkText, openUrl("https://example.org/heem-proof?from=card"))
linkText = Text("Open the page")
`;

type Content = string | { type: string; text?: string }[] | null;
type Message = { role: string; content?: Content };
type Request = {
  messages?: Message[];
  tools?: { function: { name: string } }[];
};
type Reply =
  | { words: string }
  | { toolName: string; arguments: object; pauseMs?: number };

const textOf = (content: Content | undefined): string =>
  typeof content === "string"
    ? content
    : (content ?? []).map((part) => part.text ?? "").join("");

function choose(request: Request): Reply {
  const messages = request.messages ?? [];
  const lastUser = messages.map((message) => message.role).lastIndexOf("user");
  const said = textOf(messages[lastUser]?.content).trim();
  // The results of the tools this turn called, in order.
  const results = messages
    .slice(lastUser + 1)
    .filter((message) => message.role === "tool")
    .map((message) => textOf(message.content));
  const offered = (name: string) =>
    (request.tools ?? []).some((tool) => tool.function.name === name);
  const show = (card: string): Reply =>
    offered(SHOW_TOOL)
      ? { toolName: SHOW_TOOL, arguments: { screen_text: card } }
      : { words: "This device was not offered cards." };
  const shown = results.at(-1)?.includes('"shown":true');
  /** Calls the tool once, then says what it answered. */
  const callOnce = (toolName: string, args: object): Reply => {
    if (results.length > 0)
      return { words: `${toolName} answered: ${results.at(-1)}` };
    return offered(toolName)
      ? { toolName, arguments: args }
      : { words: `This device was not offered ${toolName}.` };
  };
  if (/open the settings/i.test(said)) return callOnce(SETTINGS_TOOL, {});
  if (/set the joined alarm/i.test(said)) {
    const inTwoHours = new Date(Date.now() + 2 * 60 * 60 * 1000);
    const time = inTwoHours.toTimeString().slice(0, 5);
    return callOnce(ALARM_TOOL, { time, label: "Joined alarm" });
  }

  const answer = said.match(/^On the card \S+ the person chose .*/s);
  if (answer) {
    const entered = said.split("exactly as typed: ")[1] ?? said;
    return { words: `You entered: ${entered}` };
  }
  if (/card with inputs/i.test(said)) {
    if (shown) return { words: "Here is the card." };
    if (results.length === 0) return show(WRONG_CARD);
    if (results.length === 1) return show(RIGHT_CARD);
    return { words: `The card was refused: ${results.at(-1)}` };
  }
  if (/card with a link/i.test(said)) {
    if (shown) return { words: "Here is the link." };
    if (results.length === 0) return show(LINK_CARD);
    return { words: `The card was refused: ${results.at(-1)}` };
  }
  const other = otherCard(said, results);
  if (other) return "card" in other ? show(other.card) : other;
  const video = /play the test video/i.test(said);
  if (video || /play the test track/i.test(said)) {
    if (shown) return { words: "Playing it." };
    if (results.length === 0) {
      const search = video
        ? { query: "Big Buck Bunny", find_kind: "video" }
        : { query: "Heem Proof Tone" };
      // "after a moment": time for the drive to do something first.
      const pauseMs = /after a moment/i.test(said) ? 4000 : 0;
      return offered(FIND_TOOL)
        ? { toolName: FIND_TOOL, arguments: search, pauseMs }
        : { words: "This device was not offered the media search." };
    }
    if (results.length === 1) {
      const card = mediaPlayerCard(JSON.parse(results[0]));
      return card ? show(card) : { words: "Nothing was found." };
    }
    return { words: `The player card was refused: ${results.at(-1)}` };
  }
  return { words: `You said: ${said}` };
}

const cut = (text: string): string[] => {
  const characters = [...text];
  const pieces: string[] = [];
  for (let at = 0; at < characters.length; at += PIECE_CHARACTERS)
    pieces.push(characters.slice(at, at + PIECE_CHARACTERS).join(""));
  return pieces;
};

let calls = 0;

/** The chunks of a reply, as OpenRouter sends them. */
function chunks(reply: Reply): object[] {
  const delta = (delta: object, finish?: string) => ({
    choices: [{ delta, ...(finish ? { finish_reason: finish } : {}) }],
  });
  if ("words" in reply) {
    return [
      ...cut(reply.words).map((content) => delta({ content })),
      delta({}, "stop"),
    ];
  }
  calls += 1;
  const call = (rest: object) => delta({ tool_calls: [{ index: 0, ...rest }] });
  return [
    call({
      id: `stub-call-${process.pid}-${calls}`,
      function: { name: reply.toolName, arguments: "" },
    }),
    ...cut(JSON.stringify(reply.arguments)).map((piece) =>
      call({ function: { arguments: piece } }),
    ),
    delta({}, "tool_calls"),
  ];
}

Bun.serve({
  hostname: "127.0.0.1",
  port,
  async fetch(request) {
    const { pathname, searchParams } = new URL(request.url);
    // A debug server gives a stand-in a dummy, never the key it was set up
    // with. Anything else is refused, so a run fails when that changes.
    const key = pathname.startsWith("/youtube/")
      ? searchParams.get("key")
      : request.headers.get("authorization")?.replace(/^Bearer /, "");
    if (key !== "not-a-real-secret") {
      console.log(`[stub-openrouter] refused a real-looking key: ${pathname}`);
      return new Response("{}", { status: 401 });
    }
    // The stand-in for GitHub: it keeps each issue it is sent. The server is
    // pointed here with HEEM_TEST_GITHUB_URL (debug builds only).
    if (pathname === "/user")
      return Response.json(
        { login: "stand-in" },
        { headers: { "x-oauth-scopes": "public_repo" } },
      );
    if (pathname.startsWith("/repos/")) {
      const text = await request.text();
      if (process.env.STUB_ISSUES_FILE)
        appendFileSync(
          process.env.STUB_ISSUES_FILE,
          `${JSON.stringify({ method: request.method, pathname, text })}\n`,
        );
      if (request.method !== "POST") return Response.json([]);
      const issue = JSON.parse(text) as { title: string; body: string };
      return Response.json(
        {
          number: 1,
          html_url: "http://127.0.0.1/issues/1",
          state: "open",
          ...issue,
        },
        { status: 201 },
      );
    }
    // The stand-in for YouTube's search: there is no API key. It finds one
    // public video, the one the media trial used. The server is pointed here
    // with HEEM_TEST_YOUTUBE_URL (debug builds only).
    if (pathname === "/youtube/v3/videos")
      return Response.json({ items: [{ id: VIDEO_ID }] });
    if (pathname === "/youtube/v3/search")
      return Response.json({
        items: [
          {
            id: { videoId: VIDEO_ID },
            snippet: { title: "Big Buck Bunny", channelTitle: "Blender" },
          },
        ],
      });
    if (!pathname.endsWith("/chat/completions"))
      return new Response("{}", { status: 404 });
    const body = (await request.json()) as Request;
    if (requestsFile) appendFileSync(requestsFile, `${JSON.stringify(body)}\n`);
    const reply = choose(body);
    console.log(
      `[stub-openrouter] ${"words" in reply ? `words: ${reply.words.slice(0, 120)}` : `calls ${reply.toolName}`}`,
    );
    if ("pauseMs" in reply && reply.pauseMs) await Bun.sleep(reply.pauseMs);
    const events = [
      ...chunks(reply).map((chunk) => JSON.stringify(chunk)),
      "[DONE]",
    ];
    const encoder = new TextEncoder();
    let next = 0;
    const stream = new ReadableStream<Uint8Array>({
      async pull(controller) {
        controller.enqueue(encoder.encode(`data: ${events[next]}\n\n`));
        next += 1;
        if (next === events.length) controller.close();
        else await Bun.sleep(PIECE_PAUSE_MS);
      },
    });
    return new Response(stream, {
      headers: { "content-type": "text/event-stream" },
    });
  },
});
console.log(`[stub-openrouter] listening on 127.0.0.1:${port}`);
