// How many household pages can a small server hear at once? A release build of the
// server is held to a few processor cores and little memory, and 1, 2, 4 and 8
// pages stream their microphones to it. See docs/reference/listening-pages.md.
//
//   bun packages/bridge/e2e/measure/listening-pages.ts <cores> <memory in GB>
//
// Run it with `just measure-listening-pages`. It needs Linux with systemd, sudo
// without a password, and the port 11434 of Ollama free.
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import process from "node:process";
import { sleep } from "./connection";
import {
  type LimitedServer,
  startLimitedServer,
  type Usage,
} from "./limited-server";
import { hear, PageVoice } from "./page-voice";
import {
  FRAME_MS,
  ROUND_S,
  type Room,
  roomWith,
  silentRoom,
  talkingRoom,
} from "./room-sound";
import {
  keepModels,
  openPage,
  setUpTalkingHome,
  startLanguageModel,
  type TalkingHome,
} from "./talking-home";

const PAGE_COUNTS = [1, 2, 4, 8];
/** Each number of pages hears at least this many wake phrases, */
const FEWEST_PHRASES = 6;
/** and each page this many: every wording once. */
const FEWEST_ROUNDS = 3;
const SILENCE_S = 30;
/** One try to wake the server before it is measured. */
const WARM_UP_S = 12;
const WARM_UP_TRIES = 6;

/** The server is done with the sound when it uses less than this of one core. */
const DONE_BELOW_CORES = 0.1;
const DONE_LOOK_MS = 250;
/** So many times in a row: between two pieces of work it is quiet too. */
const DONE_QUIET_LOOKS = 4;
/** The most sound that the server lets wait is ten seconds. */
const DONE_WAIT_MS = 30_000;

/** The server kept up when it had at most this much work left after the sound, */
const MOST_WORK_LEFT_S = 1;
/** and its first message came at most this long after each phrase. */
const LATE_AFTER_S = 3;
/**
 * This program may be so much late, with a frame of the sound or with a look at the
 * server after it. A row in which it was later is of no use.
 */
const MOST_PROGRAM_LATE_MS = 100;

interface Row extends Usage {
  pages: number;
  isTalk: boolean;
  phrases: number;
  /**
   * From the last sound of each phrase that woke the server to the first message,
   * in seconds, from fast to slow. Also of the late ones.
   */
  reactions: number[];
  /** Phrases without any wake. */
  missed: number;
  /** Wakes that belong to no phrase. */
  extraWakes: number;
  /** How long the server worked on after the last sound. `null`: it never rested. */
  workLeftS: number | null;
  senderLateMs: number;
  /** The most that a look at the server after the last sound was late. */
  lookLateMs: number;
  waitingBytes: number;
}

interface FailedRow {
  pages: number;
  isTalk: boolean;
  failure: string;
}

/**
 * Until the server rests, from when the last sound was sent. Gives how long it
 * worked on, in seconds: up to the first of the quiet looks in a row. A look that
 * comes late sees work of a longer time, so it also gives how late they came.
 */
async function timeUntilDone(server: LimitedServer, lastSoundAt: number) {
  let last = { at: performance.now(), used: server.processorSeconds() };
  let lookLateMs = last.at - lastSoundAt;
  let quietSince = lastSoundAt;
  let quietLooks = 0;
  while (performance.now() - lastSoundAt < DONE_WAIT_MS) {
    await sleep(DONE_LOOK_MS);
    const now = { at: performance.now(), used: server.processorSeconds() };
    lookLateMs = Math.max(lookLateMs, now.at - last.at - DONE_LOOK_MS);
    const cores = (now.used - last.used) / ((now.at - last.at) / 1000);
    if (cores >= DONE_BELOW_CORES) quietLooks = 0;
    else if (++quietLooks === 1) quietSince = last.at;
    if (quietLooks >= DONE_QUIET_LOOKS) {
      return { workLeftS: (quietSince - lastSoundAt) / 1000, lookLateMs };
    }
    last = now;
  }
  return { workLeftS: null, lookLateMs };
}

/**
 * Give each wake to the phrase before it, and each phrase one wake at most. A wake
 * that comes after the talk began still counts for a phrase without one, as a
 * late one: the talk could have caused it too.
 */
function matchWakes(wakes: number[], room: Room, sentAtMs: number[]) {
  const phrases = room.phrases.map(({ startS, endS }) => {
    const frameAt = (atS: number) => (atS * 1000) / FRAME_MS;
    return {
      startedAt: sentAtMs[Math.floor(frameAt(startS))] ?? 0,
      endedAt: sentAtMs[Math.ceil(frameAt(endS)) - 1] ?? 0,
      reactionS: undefined as number | undefined,
    };
  });
  let extraWakes = 0;
  for (const at of wakes) {
    // One from before the first sound is of the warm-up.
    if (at < (sentAtMs[0] ?? 0)) continue;
    const phrase = phrases.filter(({ startedAt }) => startedAt <= at).at(-1);
    if (!phrase || phrase.reactionS !== undefined) extraWakes++;
    else phrase.reactionS = (at - phrase.endedAt) / 1000;
  }
  const reactions = phrases.flatMap(({ reactionS }) => reactionS ?? []);
  return { reactions, missed: phrases.length - reactions.length, extraWakes };
}

/**
 * The first page says the wake phrase until the server answers, so that it has
 * its models loaded and used once. All pages hear silence meanwhile.
 */
async function warmUp(voices: PageVoice[], phrases: number[][]) {
  const [first] = voices;
  for (let attempt = 0; attempt < WARM_UP_TRIES; attempt++) {
    const phrase = phrases[attempt % phrases.length] ?? [];
    await hear(
      voices.map((voice) => ({
        voice,
        room: voice === first ? roomWith(phrase, WARM_UP_S) : silentRoom(),
      })),
      WARM_UP_S,
    );
    if (first?.wakes.length && voices.every(({ isIdle }) => isIdle)) return;
  }
  throw new Error("the server did not hear its wake phrase before the start");
}

async function measure(
  dataDir: string,
  limit: { cores: number; memoryGb: number },
  home: TalkingHome,
  pages: number,
  isTalk: boolean,
): Promise<Row> {
  // A new server each time: its memory is not given back, so what a larger
  // number of pages took would count for the next.
  const server = await startLimitedServer(dataDir, limit);
  const voices: PageVoice[] = [];
  try {
    await server.enginesBuilt();
    for (const credential of home.credentials.slice(0, pages)) {
      voices.push(new PageVoice(await openPage(server.port, credential)));
    }
    await warmUp(voices, home.phrases);

    const rounds = isTalk
      ? Math.max(FEWEST_ROUNDS, Math.ceil(FEWEST_PHRASES / pages))
      : 0;
    const listeners = voices.map((voice, page) => ({
      voice,
      room: isTalk
        ? talkingRoom(page, rounds, home.phrases, home.talk)
        : silentRoom(),
    }));
    const stopWatching = server.watch();
    const heard = await hear(listeners, isTalk ? rounds * ROUND_S : SILENCE_S);
    // The last phrase of every room is over for seconds by now. What the server
    // still has to do for it is work that is left.
    const usage = stopWatching();
    const lastSoundAt = Math.max(
      ...heard.sentAtMs.map((sentAtMs) => sentAtMs.at(-1) ?? 0),
    );
    const left = await timeUntilDone(server, lastSoundAt);
    // The work of a page that is gone is gone too.
    const closed = voices.find(({ connection }) => connection.closedBecause);
    if (closed) {
      throw new Error(
        `a page, after its last sound: ${closed.connection.closedBecause}`,
      );
    }

    const matched = listeners.map(({ voice, room }, page) =>
      matchWakes(voice.wakes, room, heard.sentAtMs[page] ?? []),
    );
    const sumOf = (count: "missed" | "extraWakes") =>
      matched.reduce((sum, one) => sum + one[count], 0);
    return {
      ...usage,
      ...left,
      pages,
      isTalk,
      phrases: rounds * pages,
      reactions: matched
        .flatMap(({ reactions }) => reactions)
        .sort((a, b) => a - b),
      missed: sumOf("missed"),
      extraWakes: sumOf("extraWakes"),
      senderLateMs: heard.senderLateMs,
      waitingBytes: heard.waitingBytes,
    };
  } finally {
    for (const voice of voices) voice.close();
    await server.stop();
  }
}

function median(sorted: number[]) {
  const middle = (sorted.length - 1) / 2;
  const low = sorted[Math.floor(middle)] ?? 0;
  const high = sorted[Math.ceil(middle)] ?? 0;
  return (low + high) / 2;
}

const percent = (share: number) => `${Math.round(share * 100)}%`;
const seconds = (value: number) => `${value.toFixed(2)} s`;

const COLUMNS = [
  "Pages",
  "Sound",
  "Kept up with the sound",
  "Processor, mean",
  "Processor, highest second",
  "Memory, highest",
  "Phrases heard in time",
  "Late",
  "Missed",
  "Extra wakes",
  "First message, median",
  "First message, slowest",
  "Work left after the last sound",
  "Sound sent late by at most",
  "Looked at the server late by at most",
  "Highest `bufferedAmount` of one page",
];

const countLate = (row: Row) =>
  row.reactions.filter((reaction) => reaction > LATE_AFTER_S).length;

/** What the row says about the server, and no more than that. */
function keptUp(row: Row) {
  if (row.senderLateMs > MOST_PROGRAM_LATE_MS) {
    return "not usable: the sound was sent late";
  }
  if (row.lookLateMs > MOST_PROGRAM_LATE_MS) {
    return "not usable: the work left was looked at late";
  }
  const isDone = row.workLeftS !== null && row.workLeftS <= MOST_WORK_LEFT_S;
  if (!isDone || countLate(row) > 0) return "no";
  if (row.missed > 0) return `not known: ${row.missed} missed`;
  return "yes";
}

function tableLine(row: Row | FailedRow) {
  const sound = row.isTalk ? "talk" : "silence";
  if ("failure" in row) {
    const why = row.failure.split("\n")[0]?.replaceAll("|", "/");
    const empty = COLUMNS.slice(3).map(() => " |");
    return `| ${row.pages} | ${sound} | not measured: ${why} |${empty.join("")}`;
  }
  const slowest = row.reactions.at(-1);
  const ofTalk = (count: number | string) => (row.isTalk ? count : "-");
  const late = countLate(row);
  const cells = [
    row.pages,
    sound,
    keptUp(row),
    percent(row.meanProcessor),
    percent(row.highestProcessor),
    `${Math.round(row.highestMemoryMb)} MB`,
    ofTalk(`${row.reactions.length - late} of ${row.phrases}`),
    ofTalk(late),
    ofTalk(row.missed),
    row.extraWakes,
    slowest === undefined ? "-" : seconds(median(row.reactions)),
    slowest === undefined ? "-" : seconds(slowest),
    row.workLeftS === null
      ? `still busy after ${DONE_WAIT_MS / 1000} s`
      : seconds(row.workLeftS),
    `${Math.round(row.senderLateMs)} ms`,
    `${Math.round(row.lookLateMs)} ms`,
    `${row.waitingBytes} bytes`,
  ];
  return `| ${cells.join(" | ")} |`;
}

/** One core of this machine, for comparing it with another one. */
function oneCoreSpeed() {
  const output = execFileSync(
    "openssl",
    ["speed", "-seconds", "5", "rsa2048"],
    { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] },
  );
  const lines = output.split("\n").filter((line) => /sign|rsa/i.test(line));
  return lines.slice(-2).join("\n");
}

const processorName = () =>
  execFileSync("lscpu", { encoding: "utf8" }).match(
    /^Model name:\s*(.+)$/m,
  )?.[1] ?? "unknown";

function report(
  limit: { cores: number; memoryGb: number },
  limitInForce: string,
  oneCore: string,
  rows: (Row | FailedRow)[],
) {
  const { user, system } = process.cpuUsage();
  return `## Listening pages: a server of ${limit.cores} cores and ${limit.memoryGb} GB

- Processor of this machine: ${processorName()}, ${cpus().length} cores, ${process.arch}.
- The limit, as the kernel says it: ${limitInForce}.
- A machine that is sold as a small server may be much slower. Run the same command there to compare one core: \`openssl speed -seconds 5 rsa2048\`. It says little about how fast a speech model runs.

\`\`\`text
${oneCore}
\`\`\`

| ${COLUMNS.join(" | ")} |
|${COLUMNS.map(() => "---|").join("")}
${rows.map(tableLine).join("\n")}

- **Kept up with the sound:** "yes" when at most ${MOST_WORK_LEFT_S} s of work was left after the last sound and every phrase was heard within ${LATE_AFTER_S} s. "No" when more work was left or a phrase was late. "Not known" when phrases were missed: the server may have dropped the sound, or the small speech model did not understand it. "Not usable" when the program that plays the pages was more than ${MOST_PROGRAM_LATE_MS} ms late, with the sound or with a look at the server after it.
- The processor is a part of the whole limit: 100% is all ${limit.cores} cores.
- The first message is counted from when the last sound of the sentence with the wake phrase was sent. The server waits for 0.3 to 0.6 seconds of silence before it takes a sentence as ended.
- The small speech model misses some phrases also when it has all the time. Compare with the row of 1 page.
- \`bufferedAmount\` is what the socket of a page had not handed to the system yet. The program that plays the pages can cause it, and so can a server that does not read.
- The program that plays the pages runs on the same machine${limit.cores < cpus().length ? ", on any core, also those of the server" : " and shares its cores"}. It used ${seconds((user + system) / 1e6)} of processor time in all.
`;
}

const [cores, memoryGb] = process.argv.slice(2).map(Number);
if (!cores || !memoryGb || cores > cpus().length) {
  throw new Error(
    `usage: listening-pages.ts <cores, at most ${cpus().length}> <memory in GB>`,
  );
}
const limit = { cores, memoryGb };
// Before the server runs, so that nothing else is measured with it.
const oneCore = oneCoreSpeed();
const dataDir = await mkdtemp(join(tmpdir(), "heem-measure-"));
const stopModel = await startLanguageModel();
const rows: (Row | FailedRow)[] = [];
try {
  const hasSpeechModels = await keepModels(dataDir);
  const server = await startLimitedServer(dataDir, limit);
  let home: TalkingHome;
  try {
    home = await setUpTalkingHome(
      server,
      hasSpeechModels,
      Math.max(...PAGE_COUNTS),
    );
  } finally {
    await server.stop();
  }
  for (const pages of PAGE_COUNTS) {
    for (const isTalk of [false, true]) {
      const what = `${pages} pages, ${isTalk ? "talk" : "silence"}`;
      console.log(`[measure] ${what}`);
      try {
        const row = await measure(dataDir, limit, home, pages, isTalk);
        rows.push(row);
        console.log(`[measure] ${what}: ${JSON.stringify(row)}`);
      } catch (error) {
        console.error(`[measure] ${what} failed:`, error);
        rows.push({ pages, isTalk, failure: String(error) });
        process.exitCode = 1;
      }
    }
  }
  const text = report(limit, server.limitInForce, oneCore, rows);
  console.log(text);
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) appendFileSync(summary, text);
} finally {
  stopModel();
  await rm(dataDir, { recursive: true, force: true });
}
// A connection that hangs must not keep the job.
process.exit();
