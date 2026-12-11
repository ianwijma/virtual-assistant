import { Banner, Button, Code, Field, Sheet } from "@heem/ui";
import { useState } from "react";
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
}) {
  const { api, onClose, onMade } = props;
  const [typedCount, setTypedCount] = useState("1");
  const [code, setCode] = useState<string>();
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);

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
