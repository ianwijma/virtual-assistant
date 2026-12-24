/// <reference types="node" />
// Point 5 of the joined release run: "open the settings" said to the desktop.
// The person sets a push-to-talk key in the app, holds it, and a synthetic
// voice is played into the microphone's null sink (MIC_SINK, set by run.sh).
// Speech to text is real; the stand-in for OpenRouter picks the tool.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  click,
  env,
  first,
  KEYS,
  pressKeys,
  sleep,
  waitFor,
} from "../../../../scripts/composed-cards-drive-tools";
import { switchTo } from "./app";

const KEY = "F9";
const WORDS = /open the settings/i;
const TOOL = "open_device_settings";

type Message = {
  role: string;
  content?: string | { text?: string }[] | null;
  tool_calls?: { function: { name: string } }[];
};

/** What the stand-in was asked so far. */
const requests = () =>
  readFileSync(env("REQUESTS_FILE"), "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as { messages: Message[] });

const textOf = ({ content }: Message) =>
  typeof content === "string"
    ? content
    : (content ?? []).map((part) => part.text ?? "").join("");

/** The person's last words of a request, and what was answered to them. */
function lastTurn({ messages }: { messages: Message[] }) {
  const at = messages.findLastIndex((message) => message.role === "user");
  return {
    said: at < 0 ? "" : textOf(messages[at]).trim(),
    calls: messages
      .slice(at + 1)
      .flatMap((message) => message.tool_calls ?? [])
      .map((call) => call.function.name),
  };
}

const settingsShown = () => first("//nav[@aria-label='Settings groups']");

async function closeSettings() {
  await pressKeys(KEYS.escape);
  await waitFor("Settings to close", async () => !(await settingsShown()));
}

function command(name: string, ...args: string[]) {
  const done = spawnSync(name, args, { encoding: "utf8" });
  if (done.status !== 0) throw new Error(`${name} failed: ${done.stderr}`);
  return done.stdout;
}

/** The words as a clip: OPEN_SETTINGS_WAV, or made now with ffmpeg's flite. */
function clip(): string {
  if (process.env.OPEN_SETTINGS_WAV) return process.env.OPEN_SETTINGS_WAV;
  const file = join(env("RUN_FOLDER"), "open-settings.wav");
  command(
    "ffmpeg",
    ...["-loglevel", "error", "-y", "-f", "lavfi"],
    ...["-i", "flite=text='Open the settings.':voice=slt"],
    ...["-ar", "16000", "-ac", "1", "-sample_fmt", "s16", file],
  );
  return file;
}

/** Whether something records from the microphone's sink: only this app can. */
function microphoneTaken(): boolean {
  const monitor = `${env("MIC_SINK")}.monitor`;
  const source = command("pactl", "list", "short", "sources")
    .split("\n")
    .map((line) => line.split("\t"))
    .find(([, name]) => name === monitor)?.[0];
  if (!source) throw new Error(`no source ${monitor}`);
  return command("pactl", "list", "short", "source-outputs")
    .split("\n")
    .some((line) => line.split("\t")[1] === source);
}

/** Adds the push-to-talk key with the real control, and leaves the settings. */
async function setPushToTalkKey() {
  await pressKeys(KEYS.control, ",");
  await waitFor("Settings", settingsShown);
  await click("Voice");
  await click("Add a key");
  await waitFor("the key field", () => first("//*[@aria-label='New key']"));
  command(env("XDOTOOL"), "key", KEY);
  await click("Save");
  await waitFor(
    "the key to be saved",
    async () => !(await first("//button[normalize-space(.)='Save']")),
  );
  await closeSettings();
}

/** Holds the key and says the words. True when the app recorded from the sink. */
async function talk(wav: string): Promise<boolean> {
  command(env("XDOTOOL"), "keydown", KEY);
  try {
    // Issue #616: the first hold can lose its opening words.
    await sleep(2000);
    const taken = microphoneTaken();
    command("paplay", `--device=${env("MIC_SINK")}`, wav);
    await sleep(1000);
    return taken;
  } finally {
    command(env("XDOTOOL"), "keyup", KEY);
  }
}

export async function settingsByVoice(): Promise<string> {
  await switchTo("main");
  await setPushToTalkKey();
  const wav = clip();
  const heard: string[] = [];
  for (let attempt = 1; attempt <= 2; attempt++) {
    if (await settingsShown())
      throw new Error("the settings were open before anything was said");
    const before = requests().length;
    const taken = await talk(wav);
    if (!taken)
      throw new Error(`the app did not record from ${env("MIC_SINK")}.monitor`);
    const turns = () => requests().slice(before).map(lastTurn);
    try {
      await waitFor(
        "the words to reach the model",
        async () => turns().some((turn) => WORDS.test(turn.said)),
        30,
      );
    } catch (error) {
      heard.push(...turns().map((turn) => turn.said));
      console.log(`[point 5] attempt ${attempt} heard: ${heard.join(" | ")}`);
      if (attempt === 2)
        throw new Error(`${String(error)}; heard: ${heard.join(" | ")}`);
      continue;
    }
    await waitFor(
      `the stand-in's ${TOOL} call`,
      async () =>
        turns().some(
          (turn) => WORDS.test(turn.said) && turn.calls.includes(TOOL),
        ),
      30,
    );
    await waitFor("the settings to open", settingsShown, 30);
    const said = turns().find((turn) => WORDS.test(turn.said))?.said;
    return `the app recorded from its own sink; settings closed before; the model got "${said}" and called ${TOOL}; settings shown, nothing typed; retries used: ${attempt - 1}`;
  }
  throw new Error("not reached");
}

/** For the points after this one. */
export async function leaveSettingsIfShown() {
  if (await settingsShown()) await closeSettings();
}
