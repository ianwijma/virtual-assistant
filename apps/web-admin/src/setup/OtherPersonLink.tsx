import type { AdminLinkRead, Bridge } from "@heem/bridge";
import { Banner, Button, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useState } from "react";
import { loadOnPurpose } from "../frame/unsavedForm";
import { onOpenedLink, openedLink } from "../openedLink";
import { forgetTyped } from "../typed/keptTyped";
import { signOut } from "./firstRun";

type Other = {
  token: string;
  /** The page the link asked for. */
  askedPath: string;
  linkName: string;
  signedInName: string;
};

/** The same link again, at the page it asked for. */
export const linkAgain = (token: string, path: string) =>
  `/#${new URLSearchParams({ admin_link: token, page: path.slice(1) })}`;

/**
 * A link of an app opened in a browser that is signed in already. When it is
 * for the same person it has no use. When it is for someone else, this says who
 * is signed in and offers to switch. It never switches by itself.
 */
export function OtherPersonLink(props: {
  bridge: Bridge;
  device?: string;
  /** The frame's way out: it asks first when something is not saved. */
  leave: (go: () => void) => void;
  /** Loads the address. A test puts its own in. */
  load?: (address: string) => void;
}) {
  const { bridge, device, leave } = props;
  const load =
    props.load ??
    ((address: string) =>
      loadOnPurpose(() => window.location.replace(address)));
  const [other, setOther] = useState<Other>();
  // Away while the frame asks about words that are not saved.
  const [away, setAway] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    const read = () => {
      const { adminLink: token, askedPath = "/" } = openedLink;
      openedLink.adminLink = undefined;
      if (!token) return;
      bridge.request("admin_link.read", { link_token: token }).then(
        (answer) => {
          // Run out or used already: whoever is signed in stays.
          if (answer.type !== "admin_link.was_read") return;
          const link = answer.body as AdminLinkRead;
          if (link.is_for_signed_in_person) return;
          setAway(false);
          setOther({
            token,
            askedPath,
            linkName: link.link_person_name,
            signedInName: link.signed_in_person_name,
          });
        },
        () => {},
      );
    };
    read();
    return onOpenedLink(read);
  }, [bridge]);

  if (!other || away || device === undefined) return null;
  const stay = () => setOther(undefined);
  const change = () => {
    setAway(true);
    leave(() => {
      setAway(false);
      setBusy(true);
      setProblem("");
      signOut(bridge, device).then(
        () => {
          forgetTyped("");
          // The page that loads takes the token out of the address again.
          load(linkAgain(other.token, other.askedPath));
        },
        (error: Error) => {
          setBusy(false);
          setProblem(error.message);
        },
      );
    });
  };
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={stay}>
        <Sheet
          kind="form"
          title={`Signed in as ${other.signedInName}`}
          onClose={stay}
          actions={
            <>
              <Button onClick={stay}>Stay</Button>
              <Button kind="primary" waiting={busy} onClick={change}>
                Switch
              </Button>
            </>
          }
        >
          {problem ? <Banner kind="error">{problem}</Banner> : null}
          <p className="type-body m-[0]">
            {`The link you opened is for ${other.linkName}. Switch to ${other.linkName}, or stay signed in as ${other.signedInName}?`}
          </p>
        </Sheet>
      </SheetLayer>
    </div>
  );
}
