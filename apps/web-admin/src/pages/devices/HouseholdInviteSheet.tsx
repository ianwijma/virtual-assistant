import { Banner, Button, Code, Field, Sheet } from "@heem/ui";
import type { ListedInvite } from "@heem/bridge";
import { useEffect, useRef, useState } from "react";
import type { DevicesApi } from "./api";
import { problemLine, SheetOverlay } from "./SheetOverlay";

/** The server counts devices in an unsigned 32-bit number. */
const MOST_DEVICES = 4294967295;

/**
 * The sheet that makes an invite for household devices. It shows the code
 * once the server has made it.
 * Provisional: the sheet asks only how many devices the invite may add (Q4).
 */
export function HouseholdInviteSheet(props: {
  api: DevicesApi;
  onClose: () => void;
  /** An invite was made: the caller reloads its list. */
  onMade: () => void;
  /**
   * The open invites, as the list holds them. The server leaves out an invite
   * that is used up, withdrawn or run out, so once the code has been in this
   * list and is gone, the sheet closes: a code is shown only while it can
   * still be claimed (decision 1515).
   */
  invites?: ListedInvite[];
}) {
  const { api, onClose, onMade, invites } = props;
  const [typedCount, setTypedCount] = useState("1");
  const [code, setCode] = useState<string>();
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);

  // The list may not hold the new code yet; only a code that was there and is gone has been claimed.
  const seenInList = useRef(false);
  const inList =
    code !== undefined && invites?.some((one) => one.code === code);
  useEffect(() => {
    if (invites === undefined || code === undefined) return;
    if (inList) seenInList.current = true;
    else if (seenInList.current) onClose();
  }, [invites, code, inList, onClose]);

  const count = Number(typedCount);
  const valid = Number.isInteger(count) && count >= 1 && count <= MOST_DEVICES;

  const make = () => {
    setSending(true);
    setProblem("");
    api.createInvite(count).then(
      (made) => {
        setSending(false);
        setCode(made.code);
        onMade();
      },
      (error: unknown) => {
        setSending(false);
        setProblem(problemLine(error));
      },
    );
  };

  return (
    <SheetOverlay onDismiss={onClose}>
      <Sheet
        kind="form"
        title="Invite a household device"
        onClose={onClose}
        actions={
          code === undefined ? (
            <>
              <Button onClick={onClose}>Cancel</Button>
              <Button
                kind="primary"
                disabled={sending || !valid}
                onClick={make}
              >
                Make invite
              </Button>
            </>
          ) : (
            <Button kind="primary" onClick={onClose}>
              Done
            </Button>
          )
        }
      >
        {problem ? <Banner kind="error">{problem}</Banner> : null}
        {code === undefined ? (
          <Field
            label="Devices it may add"
            type="number"
            value={typedCount}
            onValueChange={setTypedCount}
            min={1}
            max={MOST_DEVICES}
          />
        ) : (
          <>
            <Code value={code} readOnly aria-label="Invite code" />
            <p className="type-body">Type this code on the new device.</p>
          </>
        )}
      </Sheet>
    </SheetOverlay>
  );
}
