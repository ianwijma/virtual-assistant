/// <reference types="node" />
// The recorded replies of scripts/stub-openrouter.ts for the cards beyond the
// inputs card and the player: a timer, a checklist, an approval and the
// pickers. A card points at what the tools made, so its id is taken from the
// tool's result in the request.

/** A card a drive asks for: the tools to call first, then the card to show. */
type Recording = {
  asks: RegExp;
  calls: [
    toolName: string,
    args: (results: Result[], said: string) => object,
  ][];
  card?: (results: Result[]) => string;
  words: string;
  /** Results the server itself put in the turn, before any call of ours. */
  given?: number;
};

type Result = Record<string, unknown>;

const answerButton = (
  name: string,
) => `ok = Button(okText, Event("${name}", {}))
okText = Text("Done")`;

/** An email card by the id that the search found. */
const emailCard = (asks: RegExp, from: string): Recording => ({
  asks,
  calls: [["email_search", () => ({ from })]],
  card: ([found]) => {
    const [email] = found.emails as Result[];
    return `root = EmailCard(${JSON.stringify(email.email_id)})\n`;
  },
  words: "Here is the email.",
});

const recordings: Recording[] = [
  // What the server tells the model for Summarise and for Reply on an email.
  {
    asks: /^The person asks for a summary of the email /,
    calls: [],
    words: "In short: the bank email asks for a code.",
  },
  {
    asks: /^About the email \S+: /,
    // The server opens the email for the model.
    given: 1,
    calls: [
      [
        "email_reply",
        (_, said) => {
          const [, emailId, text] =
            said.match(/^About the email (\S+): (.*)$/s) ?? [];
          return { email_id: emailId, text };
        },
      ],
    ],
    words: "I asked before sending it.",
  },
  emailCard(/show my bank email/i, "northwind-bank"),
  emailCard(/show my plain email/i, "bob"),
  {
    asks: /tea timer/i,
    calls: [
      ["timers__set_timer", () => ({ duration_seconds: 600, label: "Tea" })],
    ],
    card: ([timer]) => `root = Column([timer, ok])
timer = TimerCard(${JSON.stringify(timer.id)})
${answerButton("timer_done")}
`,
    words: "Here is the timer.",
  },
  {
    asks: /proof list/i,
    calls: [
      ["lists__create_list", () => ({ name: "Proof list" })],
      ["lists__add_item", () => ({ list: "Proof list", text: "Oat milk" })],
    ],
    card: ([list]) => `root = Column([list, ok])
list = Checklist(${JSON.stringify(list.list_id)})
${answerButton("list_done")}
`,
    words: "Here is the list.",
  },
  {
    asks: /search my clipboard/i,
    calls: [["clipboard_search", () => ({ query: "proof" })]],
    words: "I asked for your approval.",
  },
  {
    asks: /who and where/i,
    calls: [],
    card: () => `root = Column([who, where, ok])
who = PersonPicker("Who", $/form/person, false, false)
where = DevicePicker("Where", $/form/device, false)
ok = Button(okText, Event("picked", {}))
okText = Text("Send choice")
$/form/person = []
$/form/device = []
`,
    words: "Here are the choices.",
  },
];

export type OtherReply =
  | { words: string }
  | { toolName: string; arguments: object }
  | { card: string };

/** The reply for what was said, or nothing: it is not one of these. */
export function otherCard(
  said: string,
  inTurn: string[],
): OtherReply | undefined {
  const recording = recordings.find((one) => one.asks.test(said));
  if (!recording) return undefined;
  const results = inTurn.slice(recording.given ?? 0);
  const parsed = results.map((result) => JSON.parse(result) as Result);
  const next = recording.calls[results.length];
  if (next) {
    const [toolName, args] = next;
    return { toolName, arguments: args(parsed, said) };
  }
  if (!recording.card) return { words: recording.words };
  if (results.at(-1)?.includes('"shown":true'))
    return { words: recording.words };
  if (results.length > recording.calls.length)
    return { words: `The card was refused: ${results.at(-1)}` };
  return { card: recording.card(parsed) };
}
