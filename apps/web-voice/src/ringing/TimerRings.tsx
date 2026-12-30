import { RingCard, RingScreen } from "@heem/screens";
import { Banner, Button } from "@heem/ui";
import type { ShownRing, ShownRings } from "./timerRinging";

type Answers = {
  stop: (ringKey: string) => void;
  snooze: (ringKey: string) => void;
};

/**
 * What rings here, over everything else. On a page of a person the newest one has
 * the whole screen, and the next comes after it. On a household page each has a
 * card, and so has one that nobody heard on any page.
 */
export function TimerRings({
  rings,
  isHousehold,
  answers,
}: {
  rings: ShownRings["rings"];
  isHousehold: boolean;
  answers: Answers;
}) {
  const cards = isHousehold ? rings : rings.filter(({ isMissed }) => isMissed);
  const onScreen = isHousehold
    ? undefined
    : rings.find(({ isMissed }) => !isMissed);
  const propsOf = ({
    timerKind,
    label,
    time,
    needsTouch,
    ringKey,
  }: ShownRing) => ({
    timerKind,
    label,
    time,
    needsTouch,
    onStop: () => answers.stop(ringKey),
    onSnooze: () => answers.snooze(ringKey),
  });
  return (
    <>
      {cards.length > 0 ? (
        <div
          // As wide as the page, so that no shadow is cut off. Touches beside the
          // cards go through it.
          className={`pointer-events-none fixed inset-x-0 top-[var(--safe-top,0px)] z-[300] flex max-h-[calc(100dvh-var(--safe-top,0px))] flex-col items-center gap-2 overflow-y-auto px-3 pt-3 pb-12 *:pointer-events-auto *:w-full ${isHousehold ? "*:max-w-[calc(var(--s-12)*7.5)]" : "*:max-w-[calc(var(--s-16)*6)]"}`}
        >
          {cards.map((ring) => (
            <RingCard
              key={ring.ringKey}
              isMissed={ring.isMissed}
              {...propsOf(ring)}
            />
          ))}
        </div>
      ) : null}
      {onScreen ? (
        // Each has a screen of its own: a key held on Stop stops one, not the next.
        <RingScreen key={onScreen.ringKey} {...propsOf(onScreen)} />
      ) : null}
    </>
  );
}

/** An alarm is set, and the browser rings only after a touch (decision 2769). */
export function RingNotice(props: { onTurnOn: () => void }) {
  return (
    <Banner
      kind="warning"
      action={
        <Button size="small" onClick={props.onTurnOn}>
          Turn on sound
        </Button>
      }
    >
      Heem can ring here after one touch.
    </Banner>
  );
}
