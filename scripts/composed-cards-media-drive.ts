/// <reference types="node" />
// The media player steps of the composed cards drive, in the real desktop app:
// a self-hosted track from the throwaway Navidrome, then a YouTube video in
// YouTube's own player, then a search of the logs for secrets. Run by
// scripts/composed-cards-drive.ts.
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

/** What the drive gives these steps. */
export type DriveTools = {
  run: <T>(script: string, ...args: unknown[]) => Promise<T>;
  first: (xpath: string) => Promise<string | null>;
  clickHandle: (handle: string) => Promise<unknown>;
  /** A pointer's click at a place in the window. */
  clickAt: (x: number, y: number) => Promise<unknown>;
  click: (text: string) => Promise<void>;
  say: (text: string) => Promise<void>;
  waitFor: <T>(
    what: string,
    check: () => Promise<T | null | undefined | false>,
    seconds?: number,
  ) => Promise<T>;
  sleep: (ms: number) => Promise<unknown>;
  clause: (
    name: string,
    body: () => Promise<string>,
    shot?: string,
  ) => Promise<void>;
  screenshot: (name: string) => Promise<void>;
  /** An element handle as a script argument. */
  element: (handle: string) => object;
  connectVideos: () => Promise<string>;
};

const env = (name: string): string => {
  const value = process.env[name];
  if (value === undefined) throw new Error(`${name} is not set`);
  return value;
};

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
  message_kind: string;
  player_state?: string;
  position_seconds?: number;
  error_code?: number;
};

export async function mediaInTheApp(tools: DriveTools) {
  const { run, first, clickHandle, say, waitFor, sleep, clause, screenshot } =
    tools;
  /** Every address with a key or a token that the page held. */
  const secretAddresses = new Set<string>();

  /** The sound elements that were told to play. */
  const sounds = async () => {
    const found = await run<Sound[]>(
      `return (window.__sounds || []).map((sound) => ({ time: sound.currentTime,
         duration: sound.duration, paused: sound.paused,
         source: sound.getAttribute("src") || "" }));`,
    );
    for (const sound of found)
      if (sound.source) secretAddresses.add(sound.source);
    return found;
  };
  const sound = async () => {
    const [only, ...others] = await sounds();
    if (!only) throw new Error("no sound element played");
    if (others.length) throw new Error(`${others.length + 1} sound elements`);
    return only;
  };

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

  /** A thing in the last card of the thread. */
  const inLastCard = (xpath: string) =>
    waitFor(`${xpath} in the last card`, () =>
      first(`(//*[@role='group' and @aria-label='Card'])[last()]${xpath}`),
    );
  const inSheet = (xpath: string) =>
    waitFor(`${xpath} in the sheet`, () =>
      first(`//*[@role='dialog']${xpath}`),
    );
  const sheetOpen = async () => (await first("//*[@role='dialog']")) !== null;
  const rowWords = async () =>
    run<string>("return arguments[0].innerText", tools.element(await row()));
  const row = () => inLastCard("//*[@aria-haspopup='dialog']");
  const openSheet = async () => {
    await clickHandle(await row());
    await inSheet("");
    await sleep(1000);
    // A cover's address holds a play token too.
    const covers = await run<string[]>(
      `return [...document.querySelectorAll('img[src*="/media/cover/"]')]
         .map((picture) => picture.getAttribute("src"));`,
    );
    for (const cover of covers) secretAddresses.add(cover);
  };
  const closeSheet = async () => {
    await clickHandle(await inSheet("//button[@aria-label='Close']"));
    await waitFor("the sheet to close", async () => !(await sheetOpen()));
  };

  // Keeps each sound element the page plays, and what YouTube's page says.
  await run(
    `window.__sounds = [];
     const play = HTMLMediaElement.prototype.play;
     HTMLMediaElement.prototype.play = function (...args) {
       if (!window.__sounds.includes(this)) window.__sounds.push(this);
       return play.apply(this, args);
     };
     window.__player = [];
     window.addEventListener("message", (event) => {
       if (event.data && typeof event.data.message_kind === "string")
         window.__player.push({ ...event.data, at: Date.now(), origin: event.origin });
     });`,
  );

  await clause(
    "the card appears and the track starts by itself",
    async () => {
      const cards = () =>
        run<number>(
          `return document.querySelectorAll('[role=group][aria-label=Card]').length;`,
        );
      const before = await cards();
      await say("play the test track");
      await waitFor(
        "the player card",
        async () => (await cards()) > before,
        60,
      );
      await waitFor("the sound to play", async () => {
        const [playing] = await sounds();
        return playing && !playing.paused && playing.time > 0;
      });
      const moved = await movesOn();
      const words = await rowWords();
      if (!words.includes("Heem Proof Tone"))
        throw new Error(`the row says: ${words}`);
      return `${moved}; the row: ${words.replace(/\s+/g, " ")}`;
    },
    "media-1-row",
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
        join(env("EVIDENCE"), "music-server-stream-lines.txt"),
        `${asked.join("\n")}\n`,
      );
      if (!asked.length) throw new Error("the music server logged no stream");
      return `relay address on 127.0.0.1, ${Math.round(duration)} s long; the music server logged ${asked.length} stream line(s)`;
    },
  );

  await clause(
    "pause, play and a seek to the middle",
    async () => {
      await openSheet();
      await screenshot("media-2-sheet");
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
      if (resumed.paused || resumed.time <= still.time)
        throw new Error(`after Play: ${still.time} -> ${resumed.time}`);
      // A pointer's click on the middle of the time slider. Its input is not
      // drawn (the bar lies over it), so it is aimed at by its place.
      const [x, y] = await waitFor("the time slider", () =>
        run<number[] | null>(
          `const input = document.querySelector('[role=dialog] input[aria-label=Time]');
           if (!input) return null;
           const box = input.getBoundingClientRect();
           return [Math.round(box.left + box.width / 2), Math.round(box.top + box.height / 2)];`,
        ),
      );
      await tools.clickAt(x, y);
      await sleep(2000);
      const sought = await sound();
      const middle = sought.duration / 2;
      if (Math.abs(sought.time - middle) > 10)
        throw new Error(
          `after the seek: ${sought.time.toFixed(1)} s, middle ${middle.toFixed(1)} s`,
        );
      const moved = await movesOn();
      return `paused at ${still.time.toFixed(1)} s and held; played to ${resumed.time.toFixed(1)} s; sought to ${sought.time.toFixed(1)} s of ${sought.duration.toFixed(0)}, then ${moved}`;
    },
    "media-3-sought",
  );

  await clause(
    "the track goes on over the Overview, and the card shows the time",
    async () => {
      if (await sheetOpen()) await closeSheet();
      await tools.click("Overview");
      await waitFor(
        "Chat to be left",
        async () => !(await first("//*[@aria-label='Card']")),
      );
      const moved = await movesOn();
      await screenshot("media-4-overview");
      await tools.click("Chat");
      const words = await rowWords();
      const playing = await sound();
      const shown = words.match(/Playing, (\d+):(\d\d) left/);
      if (!shown) throw new Error(`the row says: ${words}`);
      const left = Number(shown[1]) * 60 + Number(shown[2]);
      const real = playing.duration - playing.time;
      if (Math.abs(left - real) > 3)
        throw new Error(
          `the row has ${left} s left, the sound ${real.toFixed(1)} s`,
        );
      return `on the Overview ${moved}; back, the row says ${left} s left, the sound has ${real.toFixed(0)} s`;
    },
    "media-5-back",
  );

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
          const moved =
            (to.position_seconds ?? 0) - (from.position_seconds ?? 0);
          return seconds >= 5 && moved >= 4.5
            ? `"playing" from ${from.origin.replace(/:\d+$/, "")}: ${from.position_seconds?.toFixed(1)} -> ${to.position_seconds?.toFixed(1)} s in ${seconds.toFixed(1)} s`
            : null;
        },
        45,
      );
    } finally {
      writeFileSync(
        join(env("EVIDENCE"), `youtube-messages-${since}.json`),
        `${JSON.stringify(seen.map(({ origin, ...message }) => message))}\n`,
      );
    }
  }

  await clause(
    "a YouTube video plays in YouTube's own player",
    async () => {
      // The track sounds, so that the video has something to take over from.
      await openSheet();
      const play = await first(
        "//*[@role='dialog']//button[@aria-label='Play']",
      );
      if (play) await clickHandle(play);
      await closeSheet();
      await sleep(1000);
      if ((await sound()).paused) throw new Error("the track did not play");
      await tools.connectVideos();
      const since = Date.now();
      await say("play the test video");
      await waitFor("YouTube's frame", frame, 60);
      const said = await videoPlays(since);
      const source = await run<string>(
        "return arguments[0].src",
        tools.element((await frame()) as string),
      );
      secretAddresses.add(source);
      if (!source.endsWith(`/youtube/${VIDEO_ID}`))
        throw new Error("the frame is not the relay's page of the video");
      return said;
    },
    "media-6-youtube",
  );

  await clause("the track is silent while YouTube plays", async () => {
    const all = await sounds();
    if (!(await frame())) throw new Error("no YouTube frame");
    const loud = all.filter((element) => !element.paused || element.source);
    if (loud.length)
      throw new Error(
        `${loud.length} sound element(s) still play or hold a stream`,
      );
    return `${all.length} sound element(s), paused, with no stream`;
  });

  await clause("closing the card removes YouTube's frame", async () => {
    if (!(await frame())) throw new Error("no frame to close");
    await closeSheet();
    const left = await run<number>(
      "return document.querySelectorAll('iframe').length",
    );
    if (left) throw new Error(`${left} frame(s) left`);
    return "no frame left";
  });

  await clause(
    "opened again and Chat left, the frame is gone",
    async () => {
      const since = Date.now();
      await clickHandle(await row());
      await waitFor("the frame again", frame);
      const said = await videoPlays(since);
      // The sheet covers the app's bar, so a pointer cannot reach it: the
      // bar's button is pressed by script, as a launcher or a key would
      // switch the screen.
      const overview = await first(
        "//*[(self::button or self::a or @role='tab') and (normalize-space(.)='Overview' or @aria-label='Overview')]",
      );
      if (!overview) throw new Error("no Overview button");
      await run("arguments[0].click()", tools.element(overview));
      await waitFor(
        "the frame to go",
        async () =>
          (await run<number>(
            "return document.querySelectorAll('iframe').length",
          )) === 0,
        10,
      );
      return `played again (${said}); on the Overview no frame`;
    },
    "media-7-left",
  );

  await clause(
    "no log holds the password, the relay's keys or a play token",
    async () => {
      const relay = await run<string[]>(
        `const tauri = window.__TAURI_INTERNALS__;
       window.__relay = undefined;
       Promise.all([tauri.invoke("media_relay_address"), tauri.invoke("media_relay_youtube_address")])
         .then((found) => { window.__relay = found; });
       return [];`,
      ).then(() =>
        waitFor("the relay's addresses", () =>
          run<string[] | null>("return window.__relay || null"),
        ),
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
