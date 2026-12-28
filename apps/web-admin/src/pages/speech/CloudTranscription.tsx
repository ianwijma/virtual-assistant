import { Field } from "@heem/ui";
import { companyTitle, type TranscriptionCompany } from "./cloudVoices";

/** Under the speech to text choice, while a company writes down the requests: what it is sent, and its key. */
export function CloudTranscription(props: {
  company: TranscriptionCompany;
  /** Its key can also be given under "Cloud voices". */
  hasVoices: boolean;
  /** The key typed and not saved. */
  keyDraft: string;
  onKeyDraft: (key: string) => void;
}) {
  const { providerName, hasKey } = props.company;
  const title = companyTitle(providerName);
  return (
    <>
      <span className="type-caption text-text-2">
        What you say to an assistant is sent to {title} as sound: the whole
        sentence with the wake word in it, and what you and others say while a
        conversation is open. This server finds the wake word itself. Without
        the wake word, the talk key or a call nothing is sent.
        {providerName === "elevenlabs"
          ? " The names of the people and the assistants go along, so that they are written well."
          : ""}{" "}
        When {title} cannot do it, this server writes it down.
      </span>
      {hasKey && props.hasVoices ? null : (
        <Field
          label={`${title} key`}
          type="password"
          autoComplete="new-password"
          value={props.keyDraft}
          placeholder={
            hasKey ? "A key is kept. Type to replace it." : "Paste the key"
          }
          onValueChange={props.onKeyDraft}
        />
      )}
      {hasKey ? null : (
        <span className="type-caption text-danger">
          {title} has no key. Until it has one, this server writes down what you
          say.
        </span>
      )}
    </>
  );
}
