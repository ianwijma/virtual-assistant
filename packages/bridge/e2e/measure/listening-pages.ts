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
import { ROUND_S, roomWith, silentRoom, talkingRoom } from "./room-sound";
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
/** Silence at the end, in which the last answers come. */
const TAIL_S = 8;
/** One try to wake the server before it is measured. */
const WARM_UP_S = 12;
const WARM_UP_TRIES = 6;

/** The server is done with the sound when it uses less than this of one core. */
const DONE_BELOW_CORES = 0.1;
const DONE_LOOK_MS = 250;
/** The most sound that the server lets wait is ten seconds. */
const DONE_WAIT_MS = 20_000;

/** From here on the table says that the server fell behind. */
const BEHIND_AFTER_SOUND_S = 1;
const BEHIND_REACTION_S = 3;

interface Row extends Usage {
  pages: number;
  isTalk: boolean;
  phrases: number;
  /** From the end of each phrase that was heard to the first message, in seconds. */
  reactions: number[];
  falseWakes: number;
  /** How long the server worked on after the last sound. */
  worksOnS: number;
  latestFrameMs: number;
}

interface FailedRow {
  pages: number;
  isTalk: boolean;
  failure: string;
}

/** Until the server rests. Gives how long that took, in seconds. */
async function timeUntilDone(server: LimitedServer) {
  const startedAt = performance.now();
  let last = { at: startedAt, used: server.processorSeconds() };
  while (performance.now() - startedAt < DONE_WAIT_MS) {
    await sleep(DONE_LOOK_MS);
    const now = { at: performance.now(), used: server.processorSeconds() };
    const cores = (now.used - last.used) / ((now.at - last.at) / 1000);
    if (cores < DONE_BELOW_CORES) return (last.at - startedAt) / 1000;
    last = now;
  }
  return DONE_WAIT_MS / 1000;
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
    const usage = stopWatching();
    const tail = await hear(
      voices.map((voice) => ({ voice, room: silentRoom() })),
      isTalk ? TAIL_S : 1,
    );
    const worksOnS = await timeUntilDone(server);

    const reactions: number[] = [];
    let falseWakes = 0;
    for (const { voice, room } of listeners) {
      const windows = room.phrases.map(({ startS, endS, talkStartS }) => ({
        from: heard.startedAtMs + startS * 1000,
        end: heard.startedAtMs + endS * 1000,
        to: heard.startedAtMs + talkStartS * 1000,
      }));
      for (const { from, end, to } of windows) {
        const first = voice.conversationMessages.find(
          (at) => at > from && at < to,
        );
        if (first !== undefined) reactions.push((first - end) / 1000);
      }
      falseWakes += voice.wakes.filter(
        (at) =>
          at > heard.startedAtMs &&
          !windows.some(({ from, to }) => at > from && at < to),
      ).length;
    }
    return {
      ...usage,
      pages,
      isTalk,
      phrases: rounds * pages,
      reactions: reactions.sort((a, b) => a - b),
      falseWakes,
      worksOnS,
      latestFrameMs: Math.max(heard.latestMs, tail.latestMs),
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

function tableLine(row: Row | FailedRow) {
  const sound = row.isTalk ? "talk" : "silence";
  if ("failure" in row) {
    const why = row.failure.split("\n")[0]?.replaceAll("|", "/");
    return `| ${row.pages} | ${sound} | not measured: ${why} | | | | | | | | |`;
  }
  const slowest = row.reactions.at(-1);
  const isBehind =
    row.worksOnS > BEHIND_AFTER_SOUND_S || (slowest ?? 0) > BEHIND_REACTION_S;
  const cells = [
    row.pages,
    sound,
    percent(row.meanProcessor),
    percent(row.highestProcessor),
    `${Math.round(row.highestMemoryMb)} MB`,
    row.isTalk ? `${row.reactions.length} of ${row.phrases}` : "-",
    slowest === undefined ? "-" : seconds(median(row.reactions)),
    slowest === undefined ? "-" : seconds(slowest),
    row.falseWakes,
    seconds(row.worksOnS),
    isBehind ? "yes" : "no",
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
  const measured = rows.filter((row): row is Row => !("failure" in row));
  const latest = Math.max(0, ...measured.map((row) => row.latestFrameMs));
  return `## Listening pages: a server of ${limit.cores} cores and ${limit.memoryGb} GB

- Processor of this machine: ${processorName()}, ${cpus().length} cores, ${process.arch}.
- The limit, as the kernel says it: ${limitInForce}.
- A machine that is sold as a small server may be much slower. Run the same command there to compare one core: \`openssl speed -seconds 5 rsa2048\`. It says little about how fast a speech model runs.

\`\`\`text
${oneCore}
\`\`\`

| Pages | Sound | Processor, mean | Processor, highest second | Memory, highest | Phrases heard | First message, median | First message, slowest | Woke without the phrase | Works on after the sound | Fell behind |
|---|---|---|---|---|---|---|---|---|---|---|
${rows.map(tableLine).join("\n")}

- The processor is a part of the whole limit: 100% is all ${limit.cores} cores.
- The first message is counted from the end of the whole sentence with the wake phrase. The server waits for 0.3 to 0.6 seconds of silence before it takes a sentence as ended.
- The small speech model misses some phrases also when it has all the time. Compare with the row of 1 page.
- "Fell behind" is yes when the server worked on for more than ${BEHIND_AFTER_SOUND_S} s after the last sound, or a first message took more than ${BEHIND_REACTION_S} s.
- The program that plays the pages runs on the same machine${limit.cores < cpus().length ? ", on any core, also those of the server" : " and shares its cores"}. Its latest frame was ${Math.round(latest)} ms late, and it used ${seconds(process.cpuUsage().user / 1e6 + process.cpuUsage().system / 1e6)} of processor time in all.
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
