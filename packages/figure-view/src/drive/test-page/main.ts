import { createDrivePlayer } from "../drive-player";
import {
  DEFAULT_ASSISTANT_NAME,
  fakeCharacterRecord,
} from "../fake-character-store";
import { createRecordedStreamPlayer, type Recording } from "../recorded-stream";
import recordingJson from "../recordings/listen-think-speak.json";

function element<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`no element #${id}`);
  return found as T;
}

const canvas = element<HTMLCanvasElement>("stage");
const statusLine = element<HTMLDivElement>("status");
const playButton = element<HTMLButtonElement>("play");
const stopButton = element<HTMLButtonElement>("stop");

async function start() {
  const params = new URLSearchParams(location.search);
  // `?assistant=<name>` picks the assistant's character record from the fake
  // store; the figure and its choices come from the record.
  const recording = recordingJson as Recording;
  const assistantName = params.get("assistant") ?? DEFAULT_ASSISTANT_NAME;
  const record = fakeCharacterRecord(assistantName);
  if (!record) {
    statusLine.textContent = `assistant ${assistantName} | no such assistant in the fake store`;
    return;
  }
  const figure = record.figure;
  if (!figure) {
    statusLine.textContent = `assistant ${assistantName} | no figure: a sound wave is shown (not in this package)`;
    return;
  }
  const player = await createDrivePlayer(canvas, `./${figure.id}.zip`, figure);
  const stream = createRecordedStreamPlayer(recording, player);

  let started = false;
  let waitingForClick = false;
  const play = () => {
    started = true;
    waitingForClick = false;
    playButton.textContent = "Replay";
    stream.start();
  };
  playButton.addEventListener("click", play);
  playButton.disabled = false;

  // Stop cuts the speech and feeds no more of the recorded reply, so the
  // figure plays no further tags and goes back to idle.
  const stop = () => {
    stream.stop();
    player.stopSpeech();
    // The server answers a stop with idle; the recording no longer sends it.
    player.setVoiceState({ state: "idle" });
  };
  stopButton.addEventListener("click", stop);
  stopButton.disabled = false;
  // `?stopAt=<seconds>` does the same without a click, for captures.
  const stopAt = Number(params.get("stopAt"));
  if (params.has("stopAt") && Number.isFinite(stopAt)) {
    setInterval(() => {
      if (started && stream.elapsedSeconds() >= stopAt) stop();
    }, 10);
  }

  setInterval(() => {
    const who = `assistant ${assistantName} | figure ${figure.id}`;
    if (!started) {
      statusLine.textContent = waitingForClick
        ? `${who} | click Play to hear it`
        : `${who} | ready`;
      return;
    }
    const status = player.status();
    statusLine.textContent = [
      who,
      `t ${stream.elapsedSeconds().toFixed(1)} s`,
      `state ${status.figure_state}`,
      `expression ${status.expression ?? "-"}`,
      `gesture ${status.gesture ?? "-"}`,
      `queued ${status.queued_tags}`,
      `dropped ${status.dropped_tags.length}`,
    ].join(" | ");
  }, 50);

  if (params.get("autoplay") === "1") {
    // The browser may keep audio locked until a click. Then wait for the
    // Play button instead of running without sound.
    if (await audioIsUnlocked()) play();
    else waitingForClick = true;
  }
}

/** Whether an audio context may start without a click. */
async function audioIsUnlocked(): Promise<boolean> {
  const probe = new AudioContext();
  // A blocked resume never settles, so give it a moment.
  await Promise.race([
    probe.resume().catch(() => undefined),
    new Promise((resolve) => setTimeout(resolve, 300)),
  ]);
  const unlocked = probe.state === "running";
  void probe.close();
  return unlocked;
}

start().catch((error) => {
  statusLine.textContent = `error: ${String(error)}`;
});
