import type { WaitingDevice } from "@heem/bridge";
import {
  Banner,
  Button,
  Chip,
  Field,
  Icon,
  IconBox,
  PageHead,
  SettingsGrid,
  SettingsGroup,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { DevicesApi } from "./api";
import { kindIcon, kindLabel, whenWords } from "./DevicesList";
import { problemLine } from "./SheetOverlay";

/** A device that asked to join: its facts, then Approve or Reject. */
export function WaitingDevicePage(props: {
  api: DevicesApi;
  waiting: WaitingDevice;
  /** The device was approved or rejected: the caller reloads and leaves the page. */
  onDecided: () => void;
}) {
  const { api, waiting, onDecided } = props;
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState("");

  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const decide = (call: (device: string) => Promise<void>) => {
    setSending(true);
    setProblem("");
    call(waiting.device).then(
      () => {
        if (!mounted.current) return;
        setSending(false);
        onDecided();
      },
      (error: unknown) => {
        if (!mounted.current) return;
        setSending(false);
        setProblem(problemLine(error));
      },
    );
  };

  const kind = kindLabel("household", waiting.form);
  const title = `${kind} · ${waiting.match_number}`;

  return (
    <>
      <PageHead
        path={["Devices", title]}
        title={title}
        leading={
          <IconBox large>
            <Icon icon={kindIcon("household", waiting.form)} />
          </IconBox>
        }
        status={
          <Chip kind="warning" dot>
            Waiting
          </Chip>
        }
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <div className="flex flex-col items-center gap-1 text-center">
        <p className="type-display-xl m-[0]">{waiting.match_number}</p>
        <p className="type-body m-[0] text-text-2">
          Check that the device shows the same number before you approve.
        </p>
      </div>
      <SettingsGroup heading="This device">
        <SettingsGrid>
          <Field label="Kind" readOnly value={kind} />
          <Field
            label="Asked at"
            readOnly
            value={whenWords(waiting.requested_at)}
          />
          <Field label="Status" readOnly value="Waiting for approval" />
        </SettingsGrid>
      </SettingsGroup>
      <div className="flex gap-2">
        <Button
          kind="primary"
          disabled={sending}
          onClick={() => decide(api.approve)}
        >
          Approve
        </Button>
        <Button disabled={sending} onClick={() => decide(api.revoke)}>
          Reject
        </Button>
      </div>
    </>
  );
}
