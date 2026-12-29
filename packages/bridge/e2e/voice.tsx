/// <reference types="vite/client" />
// The test page for talking: the sound of the web app with a few plain buttons,
// until the call screen is there. It is built for the test only, and is no part
// of the web app.
import { useEffect, useState, useSyncExternalStore } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserSound } from "../../../apps/web-voice/src/sound/browserSound";
import { SoundNotice } from "../../../apps/web-voice/src/sound/SoundNotice";
import { browserSoundDevices } from "../../../apps/web-voice/src/sound/soundDevices";
import { bridge as coreBridge } from "./main";

const sound = createBrowserSound({
  bridge: coreBridge,
  core: coreBridge.sound,
  devices: browserSoundDevices,
  page: document,
  capabilities: { screen: true, text_input: true, web_app: true },
  keepsMicrophone: false,
});
const { bridge } = sound;

function Talking() {
  const problem = useSyncExternalStore(sound.subscribe, sound.problem);
  const [assistant, setAssistant] = useState<string>();
  const [callId, setCallId] = useState<number>();
  useEffect(
    () =>
      bridge.on("assistants.assigned", ({ assistants }) =>
        setAssistant(assistants[0]?.assistant),
      ),
    [],
  );
  useEffect(() => {
    const over = (_: unknown, { re }: { re?: number }) =>
      setCallId((now) => (re === now ? undefined : now));
    const stops = [
      bridge.on("voice.closed", over),
      bridge.on("permission.denied", over),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);
  return (
    <main>
      {problem ? (
        <SoundNotice
          problem={problem}
          onTryAgain={sound.tryAgain}
          onShowCertificate={() => {}}
        />
      ) : null}
      {callId === undefined ? (
        <button
          type="button"
          disabled={assistant === undefined}
          onClick={() => {
            if (assistant) setCallId(bridge.send("call.start", { assistant }));
          }}
        >
          Start a call
        </button>
      ) : (
        <button type="button" onClick={() => bridge.send("call.end", {})}>
          End
        </button>
      )}
    </main>
  );
}

createRoot(document.getElementById("root") as HTMLElement).render(<Talking />);
