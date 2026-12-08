import { createDrivePlayer } from "../drive-player";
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
  // `?figure=bee` loads `bee.zip`; the recording's figure is the default.
  const recording = recordingJson as Recording;
  const figureId = params.get("figure") ?? recording.figure;
  const player = await createDrivePlayer(canvas, `./${figureId}.zip`);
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
    if (!started) {
      statusLine.textContent = "ready";
      return;
    }
    const status = player.status();
    statusLine.textContent = [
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
