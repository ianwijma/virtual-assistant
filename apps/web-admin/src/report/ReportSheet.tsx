import type { Bridge, FeedbackKind } from "@heem/bridge";
import { type ReportFailure, ReportForm, sentWords } from "@heem/screens";
import { Button, changedNames, Segmented, Sheet, SheetLayer } from "@heem/ui";
import { useRef, useState } from "react";
import { unlessLost } from "../models/modelStates";
import { pageLogLines } from "./pageLogLines";

/** Files a report. Gives why it failed, or nothing when home has it. */
export type FileReport = (
  kind: FeedbackKind,
  words: string,
  /** The same on every try with the same words, so home keeps one report. */
  reportKey: string,
) => Promise<ReportFailure | undefined>;

export function createFileReport(bridge: Bridge): FileReport {
  return async (kind, words, reportKey) => {
    try {
      const answer = await unlessLost(bridge, () =>
        bridge.request("feedback.file", {
          device_report_key: reportKey,
          kind,
          words,
          // The panel comes with the server, which fills in its own version.
          app_version: "",
          platform: "web",
          device_type: "Admin panel",
          app_log_lines: pageLogLines(),
        }),
      );
      return answer.type === "feedback.filed" ? undefined : "refused";
    } catch {
      return "unreachable";
    }
  };
}

const KINDS = [
  { value: "bug_report", label: "Bug" },
  { value: "suggestion", label: "Suggestion" },
];

/** Report a bug or suggest a feature, from any page of the panel. */
export function ReportSheet(props: {
  fileReport: FileReport;
  onClose: () => void;
}) {
  const { fileReport, onClose } = props;
  const [kind, setKind] = useState<FeedbackKind>("bug_report");
  const [words, setWords] = useState("");
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<ReportFailure>();
  const [sent, setSent] = useState(false);
  const tried = useRef<{ said: string; key: string }>(undefined);

  const send = async () => {
    const said = `${kind} ${words.trim()}`;
    if (tried.current?.said !== said) {
      tried.current = { said, key: crypto.randomUUID() };
    }
    setSending(true);
    setFailure(undefined);
    const failed = await fileReport(kind, words, tried.current.key);
    setSending(false);
    setFailure(failed);
    setSent(failed === undefined);
  };

  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={onClose}>
        <Sheet
          kind="form"
          title="New report"
          onClose={onClose}
          unsaved={changedNames({ Words: "" }, { Words: sent ? "" : words })}
          save={sending ? "running" : failure ? "failed" : undefined}
          actions={sent ? <Button onClick={onClose}>Close</Button> : undefined}
        >
          {sent ? (
            <p role="status" className="type-body m-0">
              {sentWords[kind]}
            </p>
          ) : (
            <>
              <Segmented
                aria-label="Kind of report"
                block
                options={KINDS}
                value={kind}
                disabled={sending}
                onValueChange={(value) => setKind(value as FeedbackKind)}
              />
              <ReportForm
                kind={kind}
                words={words}
                onWordsChange={setWords}
                onSend={() => void send()}
                sending={sending}
                failure={failure}
              />
            </>
          )}
        </Sheet>
      </SheetLayer>
    </div>
  );
}
