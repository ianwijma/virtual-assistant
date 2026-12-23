/// <reference types="node" />
// The steps of the composed cards drive for the media player: a self-hosted
// track from the throwaway Navidrome, the playing row on the other screens, a
// YouTube video in YouTube's own player, then a search of the logs for secrets.
//
// YouTube's search is a stand-in (scripts/stub-openrouter.ts): there is no API
// key. YouTube's player and the video are the real ones, from the internet.
// Nothing is signed in, and a bot check is not worked around.
//
// Stream addresses hold the relay's key and a play token: they are kept in
// memory for the last step and never written out.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  drawnCards,
  reply,
  say,
  THREAD,
  threadScroll,
} from "./composed-cards-chat-steps";
import {
  clause,
  click,
  clickAt,
  clickHandle,
  EVIDENCE,
  element,
  env,
  first,
  KEYS,
  pressKeys,
  run,
  screenshot,
  sleep,
  waitFor,
  withDevice,
} from "./composed-cards-drive-tools";

const TRACK_TITLE = "Heem Proof Tone";
const VIDEO_ID = "aqz-KE-bpKQ";

type Sound = {
  time: number;
  duration: number;
  paused: boolean;
  source: string;
};

type PlayerMessage = {
  at: number;
  origin: string;
  player_state?: string;
  position_seconds?: number;
};

/** Every address with a key or a token that the page held. */
const secretAddresses = new Set<string>();

// ---- The sound

/** The sound elements that were told to play. */
async function sounds() {
  const found = await run<Sound[]>(
    `return (window.__sounds || []).map((sound) => ({ time: sound.currentTime,
       duration: sound.duration, paused: sound.paused,
       source: sound.getAttribute("src") || "" }));`,
  );
  for (const one of found) if (one.source) secretAddresses.add(one.source);
  return found;
}

async function sound(): Promise<Sound> {
  const [only, ...others] = await sounds();
  if (!only) throw new Error("no sound element played");
  if (others.length) throw new Error(`${others.length + 1} sound elements`);
  return only;
}

/** Throws unless the track's time moves on over at least 5 seconds. */
async function movesOn(): Promise<string> {
  const before = await sound();
  const started = Date.now();
  await sleep(6000);
  const after = await sound();
  const waited = (Date.now() - started) / 1000;
  const moved = after.time - before.time;
  if (after.paused || moved < 4.5)
    throw new Error(
      `paused: ${after.paused}; ${moved.toFixed(1)} s in ${waited.toFixed(1)} s`,
    );
  return `${before.time.toFixed(1)} -> ${after.time.toFixed(1)} s in ${waited.toFixed(1)} s, not paused`;
}

// ---- The card and its sheet

const VIDEO_TITLE = "Big Buck Bunny";

/** The player's row in the newest card with this title: the track or the video. */
const row = (title = TRACK_TITLE) =>
  waitFor(`the player's row of "${title}"`, () =>
    first(
      `(//*[@role='group' and @aria-label='Card'][contains(., '${title}')])[last()]//*[@aria-haspopup='dialog']`,
    ),
  );
const rowWords = async () =>
  run<string>("return arguments[0].innerText", element(await row()));
const inSheet = (xpath: string) =>
  waitFor(`${xpath} in the sheet`, () => first(`//*[@role='dialog']${xpath}`));
const sheetOpen = async () => (await first("//*[@role='dialog']")) !== null;

async function openSheet() {
  await clickHandle(await row());
  await inSheet("");
  await sleep(1000);
  // A cover's address holds a play token too.
  const covers = await run<string[]>(
    `return [...document.querySelectorAll('img[src*="/media/cover/"]')]
       .map((picture) => picture.getAttribute("src"));`,
  );
  for (const cover of covers) secretAddresses.add(cover);
}

async function closeSheet() {
  await clickHandle(await inSheet("//button[@aria-label='Close']"));
  await waitFor("the sheet to close", async () => !(await sheetOpen()));
}

/** A pointer's click at this part of the sheet's time slider. */
async function seek(part: number) {
  // Its input is not drawn (the bar lies over it), so it is aimed at by place.
  const [x, y] = await waitFor("the time slider", () =>
    run<number[] | null>(
      `const input = document.querySelector('[role=dialog] input[aria-label=Time]');
       if (!input) return null;
       const box = input.getBoundingClientRect();
       return [box.left + box.width * arguments[0], box.top + box.height / 2];`,
      part,
    ),
  );
  await clickAt(x, y);
}

/** To Chat with no sheet open, from wherever a step before left the app. */
async function toChat() {
  if (await settingsShown()) await leaveSettings();
  if (await sheetOpen()) await closeSheet();
  await click("Chat");
}

/** Keeps what the sound element said so far, and gives its last events. */
async function soundEvents(): Promise<string> {
  const events = await run<unknown[]>("return window.__soundEvents");
  writeFileSync(
    join(EVIDENCE, "sound-events.json"),
    `${JSON.stringify(events)}\n`,
  );
  return `last events [ms, event, readyState, s, networkState, error]: ${JSON.stringify(events.slice(-12))}`;
}

/** Waits a little for the card's row to say that it plays. */
async function cardSaysPlaying(): Promise<string> {
  let words = "";
  try {
    await waitFor(
      'the card to say "Playing"',
      async () => {
        words = (await rowWords()).replace(/\s+/g, " ").trim();
        return /Playing, \d+:\d\d left/.test(words);
      },
      10,
    );
  } catch {
    throw new Error(
      `the sound plays but the card says "${words}"; ${await soundEvents()}`,
    );
  }
  return words;
}

// ---- The playing row and the screens

const PLAYING_ROW = "//section[@aria-label='Playing']";

const inPlayingRow = (xpath: string) =>
  waitFor(`${xpath} in the playing row`, () => first(`${PLAYING_ROW}${xpath}`));

const playingRowWords = async () =>
  run<string>("return arguments[0].innerText", element(await inPlayingRow("")));

const settingsShown = () => first("//nav[@aria-label='Settings groups']");

/** Ctrl+, on the keyboard. */
async function openSettingsByKeyboard() {
  await pressKeys(KEYS.control, ",");
  await waitFor("Settings", settingsShown);
}

async function leaveSettings() {
  await pressKeys(KEYS.escape);
  await waitFor("Settings to close", async () => !(await settingsShown()));
}

/** The playing row on this screen: its time, then its Pause and Play. */
async function checkPlayingRow(screen: string): Promise<string> {
  const words = await playingRowWords();
  const playing = await sound();
  const shown = words.match(/Playing, (\d+):(\d\d) left/);
  if (!words.includes(TRACK_TITLE) || !shown)
    throw new Error(`on ${screen} the row says: ${words}`);
  const left = Number(shown[1]) * 60 + Number(shown[2]);
  const real = playing.duration - playing.time;
  if (Math.abs(left - real) > 3)
    throw new Error(
      `on ${screen} the row has ${left} s left, the sound ${real.toFixed(1)} s`,
    );
  await clickHandle(await inPlayingRow("//button[@aria-label='Pause']"));
  await sleep(500);
  const paused = await sound();
  await sleep(1500);
  const still = await sound();
  if (!still.paused || Math.abs(still.time - paused.time) > 0.1)
    throw new Error(`on ${screen} Pause: ${paused.time} -> ${still.time}`);
  await clickHandle(await inPlayingRow("//button[@aria-label='Play']"));
  await sleep(2000);
  const resumed = await sound();
  if (resumed.paused || resumed.time <= still.time) {
    await sleep(8000);
    const later = await sound();
    throw new Error(
      `on ${screen} Play: ${still.time.toFixed(1)} -> ${resumed.time.toFixed(1)}, 8 s later ${later.time.toFixed(1)}, paused ${later.paused}; row: ${(await playingRowWords()).replace(/\s+/g, " ")}; ${await soundEvents()}`,
    );
  }
  return `${screen}: ${left} s left (sound ${real.toFixed(0)}), paused at ${still.time.toFixed(1)}, on to ${resumed.time.toFixed(1)}`;
}

async function trackSteps() {
  await clause(
    "the card appears and the track starts by itself",
    async () => {
      const before = (await drawnCards()).length;
      await say("play the test track");
      await waitFor(
        "the player card",
        async () => (await drawnCards()).length > before,
        60,
      );
      await waitFor("the sound to play", async () => {
        const [playing] = await sounds();
        return playing && !playing.paused && playing.time > 0;
      });
      const moved = await movesOn();
      const words = await rowWords();
      if (!words.includes(TRACK_TITLE))
        throw new Error(`the row says: ${words}`);
      if (await first(PLAYING_ROW))
        throw new Error("the playing row is in Chat too");
      return `${moved}; the row: ${words.replace(/\s+/g, " ")}`;
    },
    "music-card",
  );

  await clause(
    "the bytes came through the relay from the music server",
    async () => {
      const { source, duration } = await sound();
      const address = new URL(source);
      if (
        address.hostname !== "127.0.0.1" ||
        !address.pathname.includes("/media/stream/")
      )
        throw new Error("the sound's address is not the relay's");
      const asked = execFileSync(
        "scripts/throwaway-navidrome.sh",
        ["logs", env("MUSIC_FOLDER")],
        { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
      )
        .split("\n")
        .filter((line) => /\/rest\/stream|Streaming/.test(line));
      writeFileSync(
        join(EVIDENCE, "music-server-stream-lines.txt"),
        `${asked.join("\n")}\n`,
      );
      if (!asked.length) throw new Error("the music server logged no stream");
      return `relay address on 127.0.0.1, ${Math.round(duration)} s long; the music server logged ${asked.length} stream line(s)`;
    },
  );
}

/** Starts the track again when it does not play, with the sheet open. */
async function playInSheet() {
  if ((await sound()).paused)
    await clickHandle(await inSheet("//button[@aria-label='Play']"));
  await waitFor("the sound", async () => !(await sound()).paused);
}

async function rowPressesStep() {
  await clause(
    "Pause and Play on the row in Settings, ten times: the position never drops",
    async () => {
      await toChat();
      await openSheet();
      await playInSheet();
      await sleep(3000);
      await closeSheet();
      await click("Settings");
      await waitFor("Settings", settingsShown);
      await inPlayingRow("");
      // The position, twenty times a second, and at each event of the element,
      // over all the presses.
      await run(
        `window.__times = [];
         const sound = window.__sounds[0];
         const note = () => window.__times.push(sound.currentTime);
         window.__timer = setInterval(note, 50);
         for (const type of ["play", "playing", "pause", "timeupdate"]) sound.addEventListener(type, note);`,
      );
      const first = (await sound()).time;
      const stuck: string[] = [];
      for (let press = 1; press <= 10; press += 1) {
        await clickHandle(await inPlayingRow("//button[@aria-label='Pause']"));
        await sleep(600);
        const still = await sound();
        if (!still.paused) stuck.push(`press ${press} did not pause`);
        await clickHandle(await inPlayingRow("//button[@aria-label='Play']"));
        await sleep(1200);
        const early = await sound();
        await sleep(800);
        const late = await sound();
        if (late.paused || late.time <= early.time)
          stuck.push(
            `press ${press} stood at ${late.time.toFixed(1)} s (paused ${late.paused})`,
          );
      }
      const times = await run<number[]>(
        "clearInterval(window.__timer); return window.__times;",
      );
      const atZero = times.filter((time) => time < 1).length;
      const last = (await sound()).time;
      await soundEvents();
      await screenshot("row-pressed");
      await leaveSettings();
      const seen = `from ${first.toFixed(1)} to ${last.toFixed(1)} s; ${atZero} of ${times.length} samples near 0`;
      if (stuck.length || atZero)
        throw new Error(`${seen}; ${stuck.join(", ") || "none stood still"}`);
      return `10 of 10; ${seen}`;
    },
  );
}

async function seekStep() {
  await clause(
    "pause, play and four seeks: the sound and the card follow",
    async () => {
      await toChat();
      await openSheet();
      // The track may not play here: an earlier step let it end, or a video
      // took over.
      await playInSheet();
      await sleep(2000);
      await screenshot("music-sheet");
      await clickHandle(await inSheet("//button[@aria-label='Pause']"));
      await sleep(500);
      const paused = await sound();
      await sleep(2000);
      const still = await sound();
      if (!still.paused || Math.abs(still.time - paused.time) > 0.1)
        throw new Error(`after Pause: ${paused.time} -> ${still.time}`);
      await clickHandle(await inSheet("//button[@aria-label='Play']"));
      await sleep(2000);
      const resumed = await sound();
      if (resumed.paused || resumed.time <= still.time) {
        await sleep(8000);
        const later = await sound();
        throw new Error(
          `after Play: ${still.time.toFixed(1)} -> ${resumed.time.toFixed(1)}, 8 s later ${later.time.toFixed(1)}, paused ${later.paused}; ${await soundEvents()}`,
        );
      }
      const seeks: string[] = [];
      for (const part of [0.5, 0.2, 0.8, 0.35]) {
        await seek(part);
        await sleep(2000);
        const sought = await sound();
        const wanted = sought.duration * part;
        if (Math.abs(sought.time - wanted) > 15)
          throw new Error(
            `after a seek to ${wanted.toFixed(0)} s: ${sought.time.toFixed(1)} s`,
          );
        await movesOn();
        await closeSheet();
        await cardSaysPlaying();
        seeks.push(`${wanted.toFixed(0)} s`);
        await openSheet();
      }
      await closeSheet();
      return `paused at ${still.time.toFixed(1)} s and held; played to ${resumed.time.toFixed(1)} s; seeks to ${seeks.join(", ")}: each time the time moved on and the card said "Playing"`;
    },
    "music-sought",
  );
}

async function playingRowSteps() {
  await clause(
    "the playing row on the Overview, Lists and Settings, with Pause and Play",
    async () => {
      const seen: string[] = [];
      await click("Overview");
      seen.push(await checkPlayingRow("Overview"));
      await screenshot("row-overview");
      await click("Lists");
      seen.push(await checkPlayingRow("Lists"));
      await screenshot("row-lists");
      await click("Settings");
      await waitFor("Settings", settingsShown);
      seen.push(await checkPlayingRow("Settings"));
      await screenshot("row-settings");
      await leaveSettings();
      return seen.join("; ");
    },
  );

  await clause(
    "a touch on the playing row goes to the card in Chat",
    async () => {
      // More of the thread, so that the card is not in view at its foot.
      await toChat();
      const before = (await drawnCards()).length;
      await say("show me another card with inputs");
      await waitFor(
        "a card below the player",
        async () => (await drawnCards()).length > before,
        60,
      );
      await say("good morning");
      await reply("You said: good morning");
      await sleep(1000);
      /** Whether the player's card lies whole in the thread's window. */
      const inView = async () =>
        run<boolean>(
          `${THREAD}
           const box = arguments[0].getBoundingClientRect();
           const frame = at.getBoundingClientRect();
           return box.top >= frame.top - 1 && box.bottom <= frame.bottom + 1;`,
          element(await row()),
        );
      if (await inView()) throw new Error("the card is in view already");
      await click("Settings");
      // A touch on the row's words, left of its buttons.
      const [x, y] = await run<number[]>(
        `const box = arguments[0].getBoundingClientRect();
         return [box.left + 120, box.top + box.height / 2];`,
        element(await inPlayingRow("")),
      );
      await clickAt(x, y);
      await waitFor("Chat", async () => !(await settingsShown()));
      await waitFor("the card in view", inView, 10);
      await sleep(2000);
      if (!(await inView())) throw new Error("the card did not stay in view");
      const focused = await run<boolean>(
        "return arguments[0].closest('[role=group][aria-label=Card]').contains(document.activeElement)",
        element(await row()),
      );
      const { below } = await threadScroll();
      return `from Settings to Chat, the card in view (${below}px of the thread below it), focus in the card: ${focused}`;
    },
    "row-to-card",
  );
}

async function rowGoneStep() {
  await clause(
    "after the last track has ended the row is gone",
    async () => {
      await toChat();
      await openSheet();
      await seek(0.96);
      await sleep(1000);
      const near = await sound();
      await closeSheet();
      await click("Overview");
      await inPlayingRow("");
      await waitFor(
        "the row to go",
        async () => !(await first(PLAYING_ROW)),
        40,
      );
      const left = await sounds();
      if (left.some((one) => !one.paused || one.source))
        throw new Error("the sound still plays or holds a stream");
      return `sought to ${near.time.toFixed(0)} s of ${near.duration.toFixed(0)}; at the end no row, no stream`;
    },
    "row-gone",
  );
}

// ---- YouTube

const frames = () =>
  run<number>("return document.querySelectorAll('iframe').length");
const frame = () => first("//*[@role='dialog']//iframe");
const playerMessages = () => run<PlayerMessage[]>("return window.__player");

/** YouTube's page says "playing" and its time moves on for 5 seconds. */
async function videoPlays(since: number): Promise<string> {
  let seen: PlayerMessage[] = [];
  try {
    return await waitFor(
      "YouTube's player to play for 5 s",
      async () => {
        seen = (await playerMessages()).filter(
          (message) => message.at >= since,
        );
        const playing = seen.filter(
          (message) => message.player_state === "playing",
        );
        const from = playing[0];
        const to = playing.at(-1);
        if (!from || !to) return null;
        const seconds = (to.at - from.at) / 1000;
        const moved = (to.position_seconds ?? 0) - (from.position_seconds ?? 0);
        return seconds >= 5 && moved >= 4.5
          ? `"playing" from ${from.origin.replace(/:\d+$/, "")}: ${from.position_seconds?.toFixed(1)} -> ${to.position_seconds?.toFixed(1)} s in ${seconds.toFixed(1)} s`
          : null;
      },
      45,
    );
  } finally {
    writeFileSync(
      join(EVIDENCE, `youtube-messages-${since}.json`),
      `${JSON.stringify(seen.map(({ origin, ...message }) => message))}\n`,
    );
  }
}

/** A YouTube source, whose search the server asks of the stand-in. */
const connectVideos = () =>
  withDevice((ask) =>
    ask(
      "media.source.connect",
      {
        source_kind: "youtube",
        display_name: "Proof videos",
        base_url: null,
        account_name: null,
        // Made up: it only reaches the stand-in.
        secret: "not-a-real-key",
      },
      "media.source.connected",
    ),
  );

/** Starts the video of the newest card again. */
async function playAgain(): Promise<string> {
  const since = Date.now();
  await clickHandle(await row(VIDEO_TITLE));
  await waitFor("the frame again", frame);
  return videoPlays(since);
}

async function videoSteps() {
  let trackSounded = false;

  await clause(
    "a YouTube video plays in YouTube's own player",
    async () => {
      await toChat();
      // The track sounds, so that the video has something to take over from.
      const before = (await drawnCards()).length;
      await run(`${THREAD} at.scrollTop = at.scrollHeight;`);
      if ((await sound()).paused) {
        await clickHandle(await row());
        // A card left unusable by a fault gives no Play: the video is still
        // tried, and the next step says that no track sounded.
        await inSheet("//button[@aria-label='Play']")
          .then(clickHandle)
          .catch(() => {});
        await closeSheet();
        await sleep(1000);
      }
      trackSounded = !(await sound()).paused;
      await connectVideos();
      const since = Date.now();
      await say("play the test video");
      await waitFor(
        "the video card",
        async () => (await drawnCards()).length > before,
        60,
      );
      await waitFor("YouTube's frame", frame, 60);
      const said = await videoPlays(since);
      const source = await run<string>(
        "return arguments[0].src",
        element((await frame()) as string),
      );
      secretAddresses.add(source);
      if (!source.endsWith(`/youtube/${VIDEO_ID}`))
        throw new Error("the frame is not the relay's page of the video");
      return said;
    },
    "video-playing",
  );

  await clause("the track is silent while YouTube plays", async () => {
    const all = await sounds();
    if (!(await frame())) throw new Error("no YouTube frame");
    if (!trackSounded) throw new Error("no track sounded before the video");
    const loud = all.filter((one) => !one.paused || one.source);
    if (loud.length)
      throw new Error(
        `${loud.length} sound element(s) still play or hold a stream`,
      );
    return `${all.length} sound element(s), paused, with no stream`;
  });

  await clause("closing the card removes YouTube's frame", async () => {
    if (!(await frame())) throw new Error("no frame to close");
    await closeSheet();
    const left = await frames();
    if (left) throw new Error(`${left} frame(s) left`);
    return "no frame left";
  });

  await clause(
    "YouTube plays and Settings is opened with the keyboard: the frame is gone",
    async () => {
      const said = await playAgain();
      await openSettingsByKeyboard();
      await waitFor("the frame to go", async () => (await frames()) === 0, 10);
      await screenshot("video-settings");
      await leaveSettings();
      return `played again (${said}); in Settings no frame`;
    },
  );

  await clause(
    "a new video card does not start while Settings is open",
    async () => {
      const before = (await drawnCards()).length;
      // The stand-in answers a few seconds later, time to open Settings.
      await say("play the test video after a moment");
      await openSettingsByKeyboard();
      if ((await drawnCards()).length > before)
        throw new Error("the card came before Settings was open");
      await waitFor(
        "the card to arrive",
        async () => (await drawnCards()).length > before,
        60,
      );
      const since = Date.now();
      await sleep(12_000);
      if (await frames()) throw new Error("a frame is there");
      const said = (await playerMessages()).filter(
        (message) => message.at >= since,
      );
      if (said.length) throw new Error(`${said.length} player messages came`);
      if ((await sounds()).some((one) => !one.paused))
        throw new Error("a sound plays");
      return "the card arrived; in 12 s no frame, no player message, no sound";
    },
    "video-held-back",
  );

  await clause(
    "it starts once Chat is seen again",
    async () => {
      const since = Date.now();
      // Settings was opened from Chat, so this is Chat again.
      await leaveSettings();
      await waitFor("YouTube's frame", frame, 30);
      const said = await videoPlays(since);
      await closeSheet();
      return said;
    },
    "video-started",
  );
}

// ---- The logs

async function secretsStep() {
  await clause(
    "no log holds the password, the relay's keys or a play token",
    async () => {
      await run(
        `const tauri = window.__TAURI_INTERNALS__;
         window.__relay = undefined;
         Promise.all([tauri.invoke("media_relay_address"), tauri.invoke("media_relay_youtube_address")])
           .then((found) => { window.__relay = found; });`,
      );
      const relay = await waitFor("the relay's addresses", () =>
        run<string[] | null>("return window.__relay || null"),
      );
      const last = (address: string) => address.split("/").at(-1) as string;
      const tokens = [...secretAddresses]
        .filter((address) => address.includes("/media/"))
        .map(last);
      if (!tokens.length) throw new Error("no play token was seen to look for");
      const secrets = new Map<string, string>([
        [
          "the music server's password",
          readFileSync(join(env("MUSIC_FOLDER"), "password"), "utf8").trim(),
        ],
        ...relay.map(
          (address, at) => [`relay key ${at + 1}`, last(address)] as const,
        ),
        ...tokens.map((token, at) => [`play token ${at + 1}`, token] as const),
      ]);
      // Every log file: the run's own, and any the app keeps in its folders.
      const logs: string[] = [];
      const walk = (folder: string, every: boolean) => {
        for (const entry of readdirSync(folder, { withFileTypes: true })) {
          const path = join(folder, entry.name);
          if (entry.isDirectory()) walk(path, every);
          else if (entry.isFile() && (every || /\.log|\/logs?\//i.test(path)))
            logs.push(path);
        }
      };
      walk(env("SERVER_LOGS"), true);
      for (const folder of env("APP_FOLDERS").split(" ")) walk(folder, false);
      let bytes = 0;
      const found: string[] = [];
      for (const path of logs) {
        bytes += statSync(path).size;
        const text = readFileSync(path, "latin1");
        for (const [name, value] of secrets)
          if (value && text.includes(value)) found.push(`${name} in ${path}`);
      }
      if (found.length) throw new Error(found.join("; "));
      if (!bytes) throw new Error("the logs are empty");
      return `${secrets.size} secrets (password, ${relay.length} keys, ${tokens.length} tokens) in none of ${logs.length} log files, ${bytes} bytes`;
    },
  );
}

/** The established connections to the relay's port, seen from this machine. */
function relayConnections(address: string): number {
  return execFileSync(
    "ss",
    ["-Htn", "state", "established", `( sport = :${new URL(address).port} )`],
    { encoding: "utf8" },
  )
    .split("\n")
    .filter(Boolean).length;
}

/**
 * Ten pauses and plays and four seeks, counting each time the sound then does
 * not move although it is not paused. The same for the app's player and for a
 * bare element, so that the two can be told apart.
 */
async function standsStill(
  index: number,
  pause: () => Promise<unknown>,
  play: () => Promise<unknown>,
  seekTo: (part: number) => Promise<unknown>,
): Promise<string> {
  const read = () =>
    run<Sound>(
      `const sound = window.__heard[arguments[0]];
       return { time: sound.currentTime, duration: sound.duration,
         paused: sound.paused, source: sound.getAttribute("src") || "" };`,
      index,
    );
  const still: string[] = [];
  let first = "";
  const look = async (what: string) => {
    const early = await read();
    await sleep(1500);
    const late = await read();
    if (late.paused || late.time <= early.time) {
      still.push(`${what} at ${late.time.toFixed(1)} s`);
      first ||= `${await soundEvents()}; relay connections: ${relayConnections(late.source)}`;
    }
  };
  for (let press = 1; press <= 10; press += 1) {
    await pause();
    await sleep(600);
    await play();
    await sleep(1200);
    await look(`press ${press}`);
  }
  for (const part of [0.5, 0.2, 0.8, 0.35]) {
    await seekTo(part);
    await sleep(2000);
    await look(`seek ${part}`);
  }
  return still.length
    ? `stood still ${still.length} of 14 times: ${still.slice(0, 3).join(", ")}; ${first}`
    : "moved all 14 times";
}

const pressInSheet = (label: string) =>
  inSheet(`//button[@aria-label='${label}']`)
    .then(clickHandle)
    .catch(() => {});

/** A bare <audio> element of this page on this address, checked the same way. */
async function bareElement(address: string): Promise<string> {
  // Its own buttons, so that play comes from a press, as in the app.
  await run(
    `const bare = new Audio(arguments[0]);
     window.__heard = [bare];
     for (const type of ["play", "pause", "playing", "waiting", "seeking", "seeked", "canplay", "stalled", "error", "ended"])
       bare.addEventListener(type, () => window.__soundEvents.push([Math.round(performance.now()),
         "bare " + type, bare.readyState, Math.round(bare.currentTime * 10) / 10, bare.networkState, bare.error?.code ?? 0]));
     for (const [id, act] of [["bare-play", () => window.__play.call(bare)], ["bare-pause", () => bare.pause()]]) {
       const button = document.createElement("button");
       button.id = id;
       button.textContent = id;
       button.style.cssText = "position:fixed;z-index:999;top:0;left:" + (id === "bare-play" ? 0 : 120) + "px;width:100px;height:40px";
       button.addEventListener("click", act);
       document.body.append(button);
     }`,
    address,
  );
  const press = async (id: string) =>
    clickHandle(await waitFor(id, () => first(`//button[@id='${id}']`)));
  await press("bare-play");
  await sleep(3000);
  const seen = await standsStill(
    0,
    () => press("bare-pause"),
    () => press("bare-play"),
    (part) =>
      run(
        "const bare = window.__heard[0]; bare.currentTime = bare.duration * arguments[0];",
        part,
      ),
  );
  await run(
    "window.__heard[0].pause(); document.querySelectorAll('[id^=bare-]').forEach((button) => button.remove());",
  );
  return seen;
}

/**
 * The app's player, then a bare element with the same file and the same sink:
 * through the same relay, and straight from the stand-in, without the relay.
 */
async function controlStep() {
  await clause("compare: the app's player", async () => {
    await toChat();
    await openSheet();
    await playInSheet();
    await run("window.__heard = [window.__sounds[0]];");
    const seen = await standsStill(
      0,
      () => pressInSheet("Pause"),
      () => pressInSheet("Play"),
      seek,
    );
    await pressInSheet("Pause");
    await closeSheet();
    return seen;
  });

  await clause("compare: a bare element through the relay", async () =>
    bareElement(
      await run<string>('return window.__sounds[0].getAttribute("src")'),
    ),
  );
  await clause("compare: a bare element without the relay", () =>
    bareElement(new URL("/tone.mp3", env("STUB_URL")).href),
  );
}

/**
 * `only`: "player" is the track, the row's presses and the seeks; "control"
 * compares the app's player with a bare element. Left out, everything.
 */
export async function mediaInTheApp(only?: string) {
  // Keeps each sound element the page plays, what it was told to do and what it
  // said, and what YouTube's page says.
  await run(
    `window.__sounds = [];
     const proto = HTMLMediaElement.prototype;
     const play = proto.play;
     window.__play = play;
     window.__soundEvents = [];
     const note = (sound, what) => window.__soundEvents.push([Math.round(performance.now()),
       what, sound.readyState, Math.round(sound.currentTime * 10) / 10, sound.networkState, sound.error?.code ?? 0]);
     for (const method of ["pause", "load"]) {
       const own = proto[method];
       proto[method] = function (...args) {
         note(this, "call " + method);
         return own.apply(this, args);
       };
     }
     const time = Object.getOwnPropertyDescriptor(proto, "currentTime");
     Object.defineProperty(proto, "currentTime", {
       configurable: true,
       get: time.get,
       set(value) {
         note(this, "call currentTime=" + Math.round(value * 10) / 10);
         time.set.call(this, value);
       },
     });
     proto.play = function (...args) {
       if (!window.__sounds.includes(this)) {
         window.__sounds.push(this);
         for (const type of ["play", "pause", "playing", "waiting", "seeking", "seeked", "canplay", "stalled", "error", "ended", "emptied"])
           this.addEventListener(type, () => note(this, type));
       }
       note(this, "call play");
       return play.apply(this, args);
     };
     window.__player = [];
     window.addEventListener("message", (event) => {
       if (event.data && typeof event.data.message_kind === "string")
         window.__player.push({ ...event.data, at: Date.now(), origin: event.origin });
     });`,
  );
  await trackSteps();
  if (only === "control") {
    await controlStep();
    return;
  }
  if (only === "player") {
    await rowPressesStep();
    await seekStep();
    return;
  }
  await playingRowSteps();
  await rowPressesStep();
  await rowGoneStep();
  await videoSteps();
  // Last of the player's steps: a seek gone wrong leaves the card unusable,
  // which would fail the steps behind it too.
  await seekStep();
  await secretsStep();
}
