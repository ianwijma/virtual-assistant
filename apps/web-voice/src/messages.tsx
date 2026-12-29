// The pages of one message.
import { couldNotClearBrowserWords } from "@heem/screens";
import { Button } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { MessageLine, MessagePage } from "./MessagePage";
import type { RefusedWhy } from "./session";

/** What a tab without the place says. */
export function OpenElsewhere({ onUseHere }: { onUseHere: () => void }) {
  return (
    <MessagePage
      title="Heem is open in another tab"
      buttons={
        <Button kind="primary" size="large" onClick={onUseHere}>
          Use here
        </Button>
      }
    />
  );
}

/** Nothing of this browser is known yet, and home does not answer. */
export function OutOfReach({ onTryAgain }: { onTryAgain: () => void }) {
  return (
    <MessagePage
      title="Home cannot be reached"
      buttons={
        <Button kind="primary" size="large" onClick={onTryAgain}>
          Try again
        </Button>
      }
    >
      <MessageLine role="status">
        Check that the server is on, and that this device is online.
      </MessageLine>
    </MessagePage>
  );
}

/** The core does not run, or it broke: only a new page gives another. */
export function CouldNotStart({ onTryAgain }: { onTryAgain: () => void }) {
  return (
    <MessagePage
      title="Heem could not start"
      buttons={
        <Button kind="primary" size="large" onClick={onTryAgain}>
          Try again
        </Button>
      }
    >
      <MessageLine role="alert">
        Close Heem in other tabs, then try again.
      </MessageLine>
    </MessagePage>
  );
}

/** How often a page in view looks whether the first set-up is finished. */
export const LOOK_AGAIN_MS = 5000;

/**
 * The first set-up of the server is not finished. The page looks again from time
 * to time while it is in view, and loads anew when the person comes back to it:
 * the server may then send it on to the household's address.
 */
export function FinishSetUp(props: {
  openPage: (url: string) => Promise<void>;
  loadAnew: () => void;
  onLookAgain: () => void;
}) {
  const { openPage, loadAnew } = props;
  useEffect(() => {
    const look = () => {
      if (document.visibilityState === "visible") loadAnew();
    };
    document.addEventListener("visibilitychange", look);
    return () => document.removeEventListener("visibilitychange", look);
  }, [loadAnew]);
  const lookAgain = useRef(props.onLookAgain);
  lookAgain.current = props.onLookAgain;
  useEffect(() => {
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") lookAgain.current();
    }, LOOK_AGAIN_MS);
    return () => clearInterval(timer);
  }, []);
  return (
    <MessagePage
      title="Finish setting up Heem"
      buttons={
        <Button kind="primary" size="large" onClick={() => void openPage("/")}>
          Open admin panel
        </Button>
      }
    >
      <MessageLine>
        An admin does this in the admin panel. Then come back here.
      </MessageLine>
    </MessagePage>
  );
}

/** The browser did not store what has to last (decision 2662). */
export function NotSaved(props: {
  isTrying?: boolean;
  onTryAgain: () => void;
}) {
  return (
    <MessagePage
      title="Heem could not save this"
      buttons={
        <Button
          kind="primary"
          size="large"
          waiting={props.isTrying}
          onClick={props.onTryAgain}
        >
          Try again
        </Button>
      }
    >
      <MessageLine role="alert">
        This browser's storage is full or blocked. A private window can block
        it.
      </MessageLine>
      <ul className="type-body m-[0] flex max-w-[340px] list-disc flex-col gap-2 pl-5 text-left text-text-2">
        <li>Close the private window and open Heem in a normal one</li>
        <li>Remove data of other websites</li>
      </ul>
    </MessagePage>
  );
}

/**
 * A reset or a sign-out was not finished, and this start could not finish it. The
 * words are those of the installed app (`start-failed.html`).
 */
export function NotCleared({ onTryAgain }: { onTryAgain: () => void }) {
  return (
    <MessagePage
      title="This device could not be cleared"
      buttons={
        <Button kind="primary" size="large" onClick={onTryAgain}>
          Try again
        </Button>
      }
    >
      <MessageLine role="alert">
        Some of what it held is still here, so Heem did not start. Try again, or
        close Heem and open it again.
      </MessageLine>
    </MessagePage>
  );
}

/** The saved copy is damaged. Only the person clears it (decision 2663). */
export function Damaged(props: {
  onTryAgain: () => void;
  /** Clears the copy. Rejects when the browser did not. */
  onReset: () => Promise<void>;
}) {
  const [isResetting, setIsResetting] = useState(false);
  const [problem, setProblem] = useState("");
  const reset = async () => {
    setIsResetting(true);
    setProblem("");
    try {
      await props.onReset();
    } catch {
      // A paused tab may stand in the way, and the browser does not say so.
      setProblem(couldNotClearBrowserWords);
      setIsResetting(false);
    }
  };
  return (
    <MessagePage
      title="Heem cannot open what this browser saved"
      buttons={
        <>
          <Button
            kind="primary"
            size="large"
            disabled={isResetting}
            onClick={props.onTryAgain}
          >
            Try again
          </Button>
          <Button
            kind="danger"
            size="large"
            waiting={isResetting}
            onClick={reset}
          >
            Reset this app
          </Button>
        </>
      }
    >
      <MessageLine>
        It is damaged. Resetting clears it here, and you set up this browser
        again. Changes that were not sent yet are lost.
      </MessageLine>
      {problem ? <MessageLine role="alert">{problem}</MessageLine> : null}
    </MessagePage>
  );
}

/** An admin did not take this device in: it waits no more. */
export function NotApproved(props: {
  why: RefusedWhy;
  onStartOver: () => void;
}) {
  return (
    <MessagePage
      title={
        props.why === "not_approved"
          ? "An admin did not approve this device"
          : "The invite of this device no longer works"
      }
      buttons={
        <Button kind="primary" size="large" onClick={props.onStartOver}>
          Start over
        </Button>
      }
    />
  );
}
