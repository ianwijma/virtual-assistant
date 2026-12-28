import type { FeedbackKind } from "@heem/bridge";
import { Banner, Button, Field } from "@heem/ui";
import { useId } from "react";
import { ReportPictures } from "./ReportPictures";

/** Why the last Send did not work: home said no, or gave no answer. */
export type ReportFailure = "refused" | "unreachable";

const labels: Record<FeedbackKind, string> = {
  bug_report: "What went wrong?",
  suggestion: "What would you like?",
};

const refusedWords: Record<FeedbackKind, string> = {
  bug_report: "The report was not sent. Try again.",
  suggestion: "The suggestion was not sent. Try again.",
};

export type ReportFormProps = {
  kind: FeedbackKind;
  /** The person's words. The caller keeps them while the settings are open. */
  words: string;
  onWordsChange: (words: string) => void;
  /** The pictures the person added, each the base64 of a JPEG. */
  pictures: readonly string[];
  /** See `ReportPictures`. */
  onAddPictures: (added: Promise<readonly string[]>) => void;
  onRemovePicture: (index: number) => void;
  /** Pictures that were picked are not ready yet: Send waits for them. */
  preparing?: boolean;
  onSend: () => void;
  /** Send is busy, and the words cannot be changed. */
  sending?: boolean;
  failure?: ReportFailure;
};

/**
 * The page of one report, without its title and way back: the words, what is
 * sent with them, and Send. The space around it is the caller's.
 */
export function ReportForm({
  kind,
  words,
  onWordsChange,
  pictures,
  onAddPictures,
  onRemovePicture,
  preparing,
  onSend,
  sending,
  failure,
}: ReportFormProps) {
  const sentId = useId();
  return (
    <div className="flex w-full min-w-[0] flex-col gap-3">
      {failure ? (
        <Banner kind="error">
          {failure === "refused"
            ? refusedWords[kind]
            : "Cannot reach home right now."}
        </Banner>
      ) : null}
      <Field
        label={labels[kind]}
        multiline
        value={words}
        onValueChange={onWordsChange}
        disabled={sending}
        aria-describedby={sentId}
      />
      <ReportPictures
        pictures={pictures}
        onAdd={onAddPictures}
        onRemove={onRemovePicture}
        preparing={preparing}
        disabled={sending}
      />
      {/* Not the field's `hint`, which is smaller than the approved line. */}
      <p id={sentId} className="type-label m-[0] text-text-2">
        Sends the app version, platform, device type and recent logs. An admin
        looks at it before it leaves home.
      </p>
      {/* As wide as the page on the phone; at the right where the settings
          have their columns. */}
      <Button
        kind="primary"
        className="md:self-end"
        disabled={words.trim() === "" || preparing}
        waiting={sending}
        onClick={onSend}
      >
        Send
      </Button>
    </div>
  );
}
