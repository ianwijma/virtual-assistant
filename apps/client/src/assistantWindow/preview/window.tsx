// Development only: the assistant's window as it is built, with fixed words and
// a still of the figure, for pictures. The page has the size of the window:
// /src/assistantWindow/preview/window.html?size=bar&state=listening&scheme=dark
import { HeemIconProvider } from "@heem/assets/icons";
import type { CallState } from "@heem/ui";
import { ReducedMotionProvider } from "@heem/ui";
import { createRoot } from "react-dom/client";
import face from "../../../../../docs/design/visual/components/screens/figure/butterfly-face.webp";
import listening from "../../../../../docs/design/visual/components/screens/figure/butterfly-listening.webp";
import "../../styles.css";
import { AssistantWindowView } from "../AssistantWindowView";
import type { WindowSize } from "../assistantWindow";

const params = new URLSearchParams(location.search);
const size = (params.get("size") ?? "small") as WindowSize;
const state = (params.get("state") ?? "ready") as CallState;
const talking = state !== "ready";
const nothing = () => {};

const root = document.getElementById("root");
if (root) {
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  createRoot(root).render(
    <ReducedMotionProvider reduced>
      <HeemIconProvider>
        <div
          className={`${params.get("scheme") ?? "light"} compact accent-tide text-text`}
        >
          <AssistantWindowView
            size={size}
            assistantName={params.get("name") ?? "Juno"}
            assistants={
              params.has("several") && !talking
                ? [
                    { assistantId: "juno", name: "Juno" },
                    { assistantId: "milo", name: "Milo" },
                  ]
                : []
            }
            assistantId="juno"
            figure={
              <img
                src={listening}
                alt=""
                style={{
                  height: size === "large" ? "var(--figure-height)" : 216,
                  // The real figure is a square.
                  aspectRatio: "1",
                  objectFit: "contain",
                }}
              />
            }
            face={
              <img
                src={face}
                alt=""
                className="size-[48px] rounded-full bg-accent-soft"
              />
            }
            state={state}
            time={state === "listening" ? "00:08" : undefined}
            words={params.get("words") ?? undefined}
            unreachable={params.has("unreachable")}
            talking={talking}
            muted={state === "muted"}
            onStart={nothing}
            onMute={nothing}
            onEnd={nothing}
            onSize={nothing}
            onClose={nothing}
            conversation={{
              entries: [
                {
                  kind: "message",
                  id: "1",
                  side: "me",
                  text: "How long for the pasta?",
                },
                {
                  kind: "message",
                  id: "2",
                  side: "assistant",
                  text: "Four minutes left. Shall I tell you when it is done?",
                },
                { kind: "message", id: "3", side: "me", text: "Yes please" },
              ],
            }}
            chatBar={{ placeholder: "Message Juno", onSend: nothing }}
          />
        </div>
      </HeemIconProvider>
    </ReducedMotionProvider>,
  );
}
