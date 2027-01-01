// The home of the measurement: set up over the connection, with local speech, a
// stand-in for the language model, one person whose voice is known, and the
// household pages, which an admin approved.
import { createServer } from "node:http";
import {
  linkKeptModels,
  startMailSink,
} from "../../../../apps/web-admin/src/pages/member/e2e/testServer";
import type {
  Capabilities,
  EnrolmentRecording,
  Granted,
  Messages,
  WaitingDevices,
  WaitingForApproval,
} from "../../src/types/protocol";
import { Connection } from "./connection";
import type { LimitedServer } from "./limited-server";
import { asHeard, FRAME_SAMPLES } from "./room-sound";

const EMAIL = "ada@example.org";
const VOICE = "en_US-ljspeech-medium";
/** A name that the small speech model knows as a word. */
const ASSISTANT = "Jeff";
const WAKE_PHRASE = `Hey ${ASSISTANT}`;
const ANSWER = "It is five minutes past noon in the kitchen.";
/** With the download of the speech models. */
const MODELS_WAIT_MS = 300_000;

/** As in web-app-wake-word.e2e.ts: the small model misses one now and then. */
const QUESTIONS = [
  `${WAKE_PHRASE}, what time is it?`,
  `${WAKE_PHRASE}, what is the time in the kitchen?`,
  `${WAKE_PHRASE}, tell me the time.`,
];

/** The sentences that a person reads to record their voice, also used as talk. */
const SENTENCES = [
  "The birch canoe slid on the smooth planks.",
  "Glue the sheet to the dark blue background.",
  "It's easy to tell the depth of a well.",
  "These days a chicken leg is a rare dish.",
  "Rice is often served in round bowls.",
];

/** What the web app says in its hello (browserPlatform/capabilities.ts). */
const PAGE_CAPABILITIES: Capabilities = {
  screen: true,
  text_input: true,
  web_app: true,
  character: "live",
};
/** And what it says once its microphone is open. */
export const LISTENING_CAPABILITIES: Capabilities = {
  ...PAGE_CAPABILITIES,
  microphone: true,
  speaker: true,
};

const hello = (capabilities: Capabilities, credential?: string) => ({
  version: { major: 1, minor: 0 },
  app_version: "measure",
  capabilities,
  ...(credential === undefined ? {} : { credential }),
});

/**
 * Stands in for Ollama, at the one address where a release build looks for it. It
 * gives the same answer to everything, at once. A test may change which with
 * `answer`.
 */
export async function startLanguageModel(answer: () => string = () => ANSWER) {
  const model = createServer((request, response) => {
    request.resume();
    request.on("end", () => {
      const line = (content: string, done: boolean) =>
        `${JSON.stringify({
          model: "stub",
          created_at: new Date().toISOString(),
          message: { role: "assistant", content },
          done,
          ...(done ? { done_reason: "stop" } : {}),
        })}\n`;
      response.writeHead(200, { "content-type": "application/x-ndjson" });
      response.end(line(answer(), false) + line("", true));
    });
  });
  await new Promise<void>((resolve, reject) => {
    model.once("error", reject);
    model.listen(11434, "127.0.0.1", resolve);
  });
  return () => void model.close();
}

/**
 * The first set-up of a new server, without speech, over this connection. It is
 * then the first admin's own, and they may approve devices with it.
 */
export async function setUpFirstAdmin(
  admin: Connection,
  mail: Awaited<ReturnType<typeof startMailSink>>,
  email: string,
  assistantName: string,
) {
  await admin.ask("session.hello", hello({ screen: true }), "session.welcome");
  await admin.ask(
    "setup.mail_account",
    {
      host: "127.0.0.1",
      port: mail.port,
      security: "none",
      username: "",
      password: "",
      from_address: "heem@example.org",
    },
    "setup.saved",
  );
  const address = {
    household_address: "casa.invalid",
    household_address_confirmed: true,
  };
  await admin.ask(
    "setup.household",
    { household_name: "Casa Test", interface_language: "en", ...address },
    "setup.saved",
  );
  await admin.ask("signin.email", { email }, "signin.code_sent");
  await admin.ask(
    "signin.code",
    { email, code: await mail.codeTo(email, 0) },
    "signin.accepted",
  );
  await admin.ask(
    "setup.ai_provider",
    {
      assistant_name: assistantName,
      language: "en",
      provider_name: "ollama",
      model_name: "stub",
      api_key: "",
      household_address: address.household_address,
    },
    "setup.saved",
  );
  await admin.ask(
    "signin.register",
    {
      kind: "personal",
      form: "desktop",
      name: "Set-up",
      capabilities: { screen: true },
    },
    "signin.granted",
  );
}

/**
 * The admin approves the one device that waits. Gives which it is, once it has
 * its name.
 */
export async function approveDevice(admin: Connection) {
  const { devices } = await admin.ask<WaitingDevices>(
    "devices.list_waiting",
    {},
    "devices.waiting_list",
  );
  const [waiting] = devices;
  if (!waiting || devices.length > 1)
    throw new Error(`${devices.length} devices wait for approval, not one`);
  await admin.ask(
    "devices.approve",
    { device: waiting.device },
    "devices.done",
  );
  return waiting.device;
}

/** Before the server starts: the speech models of an earlier run, if there are any. */
export const keepModels = linkKeptModels;

export interface TalkingHome {
  /** One for each household page. */
  credentials: string[];
  /** The wake phrase with a question, as a microphone hears it. */
  phrases: number[][];
  /** People who talk to each other. */
  talk: number[][];
}

export async function setUpTalkingHome(
  server: LimitedServer,
  hasSpeechModels: boolean,
  pages: number,
): Promise<TalkingHome> {
  const mail = await startMailSink();
  const admin = await Connection.open(server.port);
  try {
    await setUpFirstAdmin(admin, mail, EMAIL, ASSISTANT);
    await admin.ask(
      "setup.speech",
      {
        speech_to_text_provider: "local",
        text_to_speech_provider: "local",
        language: "en",
        voice: VOICE,
      },
      "setup.saved",
    );
    if (!hasSpeechModels)
      await admin.ask("models.download", {}, "models.states");

    const say = async (sentence: string) => {
      const { frames } = await admin.askUntil<Messages["speech.voice_tested"]>(
        "speech.test_voice",
        { voice_id: VOICE, language: "en", sentence },
        "speech.voice_tested",
        MODELS_WAIT_MS,
      );
      return asHeard(frames.flatMap(({ samples }) => samples));
    };
    const phrases: number[][] = [];
    for (const question of QUESTIONS) phrases.push(await say(question));
    const talk: number[][] = [];
    for (const sentence of SENTENCES) talk.push(await say(sentence));
    // The server then looks who spoke after each wake word, as in a real home.
    await admin.askUntil(
      "enrolment.submit",
      { recordings: recordingsOf(await say(`${WAKE_PHRASE}.`), talk) },
      "enrolment.done",
      MODELS_WAIT_MS,
    );

    const credentials: string[] = [];
    for (let page = 0; page < pages; page++) {
      credentials.push(await approvedPage(server.port, admin, page));
    }
    return { credentials, phrases, talk };
  } finally {
    admin.close();
    mail.stop();
  }
}

function recordingsOf(
  wakePhrase: number[],
  sentences: number[][],
): EnrolmentRecording[] {
  const framesOf = (samples: number[]) =>
    Array.from(
      { length: Math.ceil(samples.length / FRAME_SAMPLES) },
      (_, n) => {
        const frame = samples.slice(n * FRAME_SAMPLES, (n + 1) * FRAME_SAMPLES);
        while (frame.length < FRAME_SAMPLES) frame.push(0);
        return { samples: frame };
      },
    );
  return [
    ...sentences.map(() => ({
      kind: { kind: "wake_word" as const, phrase: WAKE_PHRASE },
      frames: framesOf(wakePhrase),
    })),
    ...sentences.map((sentence, index) => ({
      kind: { kind: "sentence" as const, index },
      frames: framesOf(sentence),
    })),
  ];
}

/** A household page asks to join, and the admin approves it. Gives its credential. */
async function approvedPage(port: number, admin: Connection, page: number) {
  const name = `Room ${page + 1}`;
  const connection = await Connection.open(port);
  try {
    await connection.ask(
      "session.hello",
      hello(PAGE_CAPABILITIES),
      "session.welcome",
    );
    const approved = connection.next(
      ({ type }) => type === "signin.approved",
      `the approval of ${name}`,
    );
    // Its error is thrown where it is awaited.
    approved.catch(() => {});
    const { waiting_token } = await connection.ask<WaitingForApproval>(
      "signin.ask_to_join",
      { form: "web_app", capabilities: PAGE_CAPABILITIES },
      "signin.waiting",
    );
    await approveDevice(admin);
    await approved;
    const granted = await connection.ask<Granted>(
      "signin.register",
      {
        kind: "household",
        form: "web_app",
        name,
        capabilities: PAGE_CAPABILITIES,
        waiting_token,
      },
      "signin.granted",
    );
    return granted.credential;
  } finally {
    connection.close();
  }
}

/** The page of this credential, signed in and with its microphone open. */
export async function openPage(port: number, credential: string) {
  const connection = await Connection.open(port);
  await connection.ask(
    "session.hello",
    hello(PAGE_CAPABILITIES, credential),
    "session.welcome",
  );
  connection.send("session.capabilities", {
    capabilities: LISTENING_CAPABILITIES,
  });
  return connection;
}
