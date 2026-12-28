import type { Bridge, FeedbackKind } from "@heem/bridge";
import {
  type ReportFailure,
  ReportForm,
  sentWords,
  withAdded,
} from "@heem/screens";
import { Button, changedNames, Segmented, Sheet, SheetLayer } from "@heem/ui";
import { useRef, useState } from "react";
import { unlessLost } from "../models/modelStates";
import { pageLogLines } from "./pageLogLines";

/** What a person says in a report. */
export type WrittenReport = {
  kind: FeedbackKind;
  words: string;
  /** Each the base64 of a JPEG. */
  pictures: readonly string[];
};

/** Files a report. Gives why it failed, or nothing when home has it. */
export type FileReport = (
  written: WrittenReport,
  /** The same on every try with the same report, so home keeps one. */
  reportKey: string,
) => Promise<ReportFailure | undefined>;

/** Pictures take a while over a slow connection. */
const FILE_WAIT_MS = 60_000;

export function createFileReport(bridge: Bridge): FileReport {
  return async ({ kind, words, pictures }, reportKey) => {
    try {
      const answer = await unlessLost(
        bridge,
        () =>
          bridge.request("feedback.file", {
            device_report_key: reportKey,
            kind,
            words,
            // The panel comes with the server, which fills in its own version.
            app_version: "",
            platform: "web",
            device_type: "Admin panel",
            app_log_lines: pageLogLines(),
            pictures_base64: [...pictures],
          }),
        FILE_WAIT_MS,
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

const noPictures: readonly string[] = [];

/** Report a bug or suggest a feature, from any page of the panel. */
export function ReportSheet(props: {
  fileReport: FileReport;
  onClose: () => void;
}) {
  const { fileReport, onClose } = props;
  const [kind, setKind] = useState<FeedbackKind>("bug_report");
  const [words, setWords] = useState("");
  const [pictures, setPictures] = useState(noPictures);
  const [preparing, setPreparing] = useState(false);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<ReportFailure>();
  const [sent, setSent] = useState(false);
  const tried = useRef<WrittenReport & { key: string }>(undefined);

  const addPictures = async (adding: Promise<readonly string[]>) => {
    setPreparing(true);
    const added = await adding;
    setPictures((before) => withAdded(before, added));
    setPreparing(false);
  };

  const send = async () => {
    const before = tried.current;
    // The list of pictures is a new one after every change of it.
    const isSame =
      before?.kind === kind &&
      before.words.trim() === words.trim() &&
      before.pictures === pictures;
    const key = isSame ? before.key : crypto.randomUUID();
    tried.current = { kind, words, pictures, key };
    setSending(true);
    setFailure(undefined);
    const failed = await fileReport({ kind, words, pictures }, key);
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
          unsaved={
            sent
              ? []
              : changedNames(
                  { Words: "", Pictures: 0 },
                  { Words: words, Pictures: pictures.length },
                )
          }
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
                pictures={pictures}
                onAddPictures={(added) => void addPictures(added)}
                onRemovePicture={(index) =>
                  setPictures((before) =>
                    before.filter((_, other) => other !== index),
                  )
                }
                preparing={preparing}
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
