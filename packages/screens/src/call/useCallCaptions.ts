import type { Bridge, SpeechClause } from "@heem/bridge";
import type { CallCaptions } from "@heem/ui";
import { useEffect, useState } from "react";
import { captionWords } from "./captionWords";

/**
 * What the assistant says at this moment, for the captions of a call. The
 * server names each clause with the place of its sound, and the device reports
 * how much was heard, as for the figure's mouth. The words of a reply come
 * well before its sound, so they cannot be used. None while nothing sounds.
 */
export function useCallCaptions(bridge: Bridge): CallCaptions | undefined {
  const [caption, setCaption] = useState<CallCaptions>();
  useEffect(() => {
    let clauses: SpeechClause[] = [];
    let speaking = false;
    // The clause that shows; -1: none.
    let shown = -1;
    const show = (heard: number) => {
      if (heard === shown) return;
      shown = heard;
      setCaption(captionWords(clauses, heard));
    };
    const forget = () => {
      show(-1);
      clauses = [];
      speaking = false;
    };
    const stops = [
      bridge.on("voice.speech_clause", (clause) => {
        // A new answer counts its samples from 0 again.
        if (clause.clause_start_sample === 0) {
          show(-1);
          clauses = [];
        }
        // Speech without captions, such as a notification that is read out.
        if (clause.clause_text) clauses.push(clause);
      }),
      bridge.on("voice.state", ({ state }) => {
        // Nobody talks any more: the next one may be someone else.
        if (state === "idle") return forget();
        speaking = state === "speaking";
        // Also while an answer is paused: it goes on from where it was.
        if (!speaking) show(-1);
      }),
      bridge.on("voice.played", ({ samples_played, playback_stopped }) => {
        // At 0 the sound has not begun.
        if (!speaking || playback_stopped || samples_played === 0)
          return show(-1);
        // They come in the order of their sound.
        const begun = clauses.filter(
          (clause) => clause.clause_start_sample <= samples_played,
        );
        show(begun.length - 1);
      }),
      bridge.on("voice.closed", forget),
      bridge.on("session.connect_failed", forget),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);
  return caption;
}
