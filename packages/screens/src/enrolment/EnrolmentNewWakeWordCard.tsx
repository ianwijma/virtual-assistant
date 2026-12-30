import { Microphone, X } from "@heem/assets/icons";
import { Button, Card, Icon } from "@heem/ui";
import { useEffect, useState } from "react";
import type { ClosedCards } from "./recorder";
import {
  type EnrolmentApp,
  useDrawnAsPhone,
  type WakeWordName,
} from "./screen";

export type EnrolmentNewWakeWordCardProps = {
  app: EnrolmentApp;
  closedCards: ClosedCards;
  /** The wake words still to record while a voice is recorded. Empty hides the card. */
  newWakeWords: WakeWordName[];
  onRecord: () => void;
};

/**
 * The card in the assistant's area that offers a new wake word. It shows while
 * at least one of the wake words has no closed row; its cross closes every one
 * of them (kept on this device). No sentence, on the phone or the desktop.
 */
export function EnrolmentNewWakeWordCard({
  app,
  closedCards,
  newWakeWords,
  onRecord,
}: EnrolmentNewWakeWordCardProps) {
  const [closed, setClosed] = useState<boolean | undefined>(undefined);
  const phrases = newWakeWords.map((wakeWord) => wakeWord.phrase).join("\n");
  useEffect(() => {
    let stopped = false;
    const names = phrases === "" ? [] : phrases.split("\n");
    closedCards
      .closedWakeWordPhrases()
      .then((closedPhrases) => {
        if (!stopped) {
          setClosed(names.every((phrase) => closedPhrases.includes(phrase)));
        }
      })
      .catch(() => {
        if (!stopped) setClosed(false);
      });
    return () => {
      stopped = true;
    };
  }, [closedCards, phrases]);

  const phone = useDrawnAsPhone(app);
  if (newWakeWords.length === 0 || closed !== false) return null;
  return (
    // The wrapper gives the phone card the whole width, so the long title is cut by it.
    <div className={phone ? "w-full min-w-[0]" : undefined}>
      <Card
        className={phone ? "w-full" : "w-[380px]"}
        wrapTitle
        leading={<Icon icon={Microphone} />}
        title={`${newWakeWords[0].assistantName} has a new wake word`}
        end={
          <>
            <Button kind="primary" size="small" onClick={onRecord}>
              Record
            </Button>
            <Button
              kind="quiet"
              size="small"
              iconOnly
              aria-label="Put away"
              onClick={() => {
                setClosed(true);
                for (const { phrase } of newWakeWords) {
                  void closedCards.closeWakeWordCard(phrase).catch(() => {});
                }
              }}
            >
              <Icon icon={X} small />
            </Button>
          </>
        }
      />
    </div>
  );
}
