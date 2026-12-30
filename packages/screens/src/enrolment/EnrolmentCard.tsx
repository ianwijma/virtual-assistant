import { Microphone, X } from "@heem/assets/icons";
import { Button, Card, Icon } from "@heem/ui";
import { useEffect, useState } from "react";
import type { ClosedCards } from "./recorder";
import { type EnrolmentApp, useDrawnAsPhone } from "./screen";

/** The name this card is kept under in the closed cards of the device. */
export const enrolmentCardName = "voice_enrolment";

export type EnrolmentCardProps = {
  app: EnrolmentApp;
  closedCards: ClosedCards;
  /** A recorded voice hides the card. */
  voiceRecorded: boolean;
  onRecord: () => void;
};

/**
 * The card under the assistant's figure that offers "Record your voice". It
 * is hidden while closed with its cross (kept on this device) or when a voice
 * is recorded. The phone card keeps the title only.
 */
export function EnrolmentCard({
  app,
  closedCards,
  voiceRecorded,
  onRecord,
}: EnrolmentCardProps) {
  const [closed, setClosed] = useState<boolean | undefined>(undefined);
  useEffect(() => {
    let stopped = false;
    closedCards
      .isClosed(enrolmentCardName)
      .then((isClosed) => {
        if (!stopped) setClosed(isClosed);
      })
      .catch(() => {
        if (!stopped) setClosed(false);
      });
    return () => {
      stopped = true;
    };
  }, [closedCards]);

  const phone = useDrawnAsPhone(app);
  if (voiceRecorded || closed !== false) return null;
  return (
    <Card
      className={phone ? "w-full" : "w-[380px]"}
      leading={<Icon icon={Microphone} />}
      title="Record your voice"
      description={phone ? undefined : "So shared devices know you."}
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
              void closedCards.close(enrolmentCardName).catch(() => {});
            }}
          >
            <Icon icon={X} small />
          </Button>
        </>
      }
    />
  );
}
