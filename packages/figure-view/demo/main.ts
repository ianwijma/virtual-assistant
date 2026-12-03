import { createFigurePlayer } from "../src/index";

function element<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`no element #${id}`);
  return found as T;
}

const canvas = element<HTMLCanvasElement>("stage");
const status = element<HTMLDivElement>("status");
const speakButton = element<HTMLButtonElement>("speak");
const fileInput = element<HTMLInputElement>("file");
const stateSelect = element<HTMLSelectElement>("state");
const fakeToggle = element<HTMLInputElement>("fake");

declare global {
  interface Window {
    figureDemo?: {
      speak: (sound?: string) => Promise<void>;
      setState: (name: string) => void;
    };
  }
}

async function start() {
  // `?figure=bee` loads `bee.zip`; the axolotl is the default.
  const figureId =
    new URLSearchParams(location.search).get("figure") ?? "axolotl";
  const player = await createFigurePlayer(canvas, `./${figureId}.zip`);
  const speak = async (sound: string = "./speech.ogg") => {
    try {
      await player.speak(sound);
      status.textContent = "live";
    } catch (error) {
      status.textContent = `error: ${String(error)}`;
    }
  };
  const setState = (name: string) => {
    player.setState(name);
    stateSelect.value = name;
  };
  window.figureDemo = { speak, setState };

  for (const name of player.stateNames) {
    stateSelect.add(new Option(name, name));
  }
  stateSelect.value = "idle";
  speakButton.addEventListener("click", () => void speak());
  fileInput.addEventListener("change", async () => {
    const file = fileInput.files?.[0];
    if (file) await player.speak(await file.arrayBuffer());
  });
  stateSelect.addEventListener("change", () => setState(stateSelect.value));
  fakeToggle.addEventListener("change", () =>
    player.setFakePose(fakeToggle.checked),
  );
  for (const control of [speakButton, fileInput, stateSelect, fakeToggle]) {
    control.disabled = false;
  }
  status.textContent = "live";

  // A recording has no click to unlock the sound: `?autospeak=<seconds>`
  // speaks once that many seconds after the figure is live.
  const autospeak = new URLSearchParams(location.search).get("autospeak");
  if (autospeak !== null) {
    const delaySeconds = Number(autospeak) || 0;
    setTimeout(() => {
      console.log("figure-demo: speaking");
      void speak();
    }, delaySeconds * 1000);
    window.addEventListener("pointerdown", () => void speak(), { once: true });
  }

  // For a recording: `?state=flying&stateafter=<seconds>` changes the state
  // that many seconds after the figure is live.
  const params = new URLSearchParams(location.search);
  const laterState = params.get("state");
  if (laterState !== null && player.stateNames.includes(laterState)) {
    const delaySeconds = Number(params.get("stateafter")) || 0;
    setTimeout(() => setState(laterState), delaySeconds * 1000);
  }
}

start().catch((error) => {
  status.textContent = `error: ${String(error)}`;
});
