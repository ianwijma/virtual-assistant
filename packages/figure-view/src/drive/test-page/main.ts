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
  const play = () => {
    started = true;
    playButton.textContent = "Replay";
    stream.start();
  };
  playButton.addEventListener("click", play);
  playButton.disabled = false;

  setInterval(() => {
    const who = `assistant ${assistantName} | figure ${figure.id}`;
    if (!started) {
      statusLine.textContent = `${who} | ready`;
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

  if (params.get("autoplay") === "1") play();
}

start().catch((error) => {
  statusLine.textContent = `error: ${String(error)}`;
});
