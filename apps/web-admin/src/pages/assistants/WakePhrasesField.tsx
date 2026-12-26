import { Plus, X } from "@heem/assets/icons";
import { Button, Chip, Field, Icon, SettingsField } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { SpeechApi } from "../speech/api";
import type { NewAssistant } from "./api";
import {
  withoutSpelling,
  withoutWakePhrase,
  withSpelling,
  withWakePhrase,
} from "./assistantDraft";

/** How the server hears a phrase that was just added. */
type Tried = { phrase: string; suggestions: string[] | "asking" };

/**
 * The wake phrases of an assistant and their other spellings. A phrase that is
 * added is said once by the server's own voice; what its speech to text makes
 * of it, and would not react to, is offered as another spelling.
 */
export function WakePhrasesField<Draft extends NewAssistant>(props: {
  draft: Draft;
  /** Without one nothing is suggested: a member may not test speech. */
  speechApi: SpeechApi | null;
  onChange: (change: (now: Draft) => Draft) => void;
  /** What is typed for a new phrase and not added yet. */
  phrase: string;
  onPhraseChange: (phrase: string) => void;
}) {
  const { draft, speechApi, onChange, phrase, onPhraseChange } = props;
  const [tried, setTried] = useState<Tried>();
  const latest = useRef(0);
  useEffect(
    () => () => {
      latest.current = -1;
    },
    [],
  );

  const add = () => {
    const added = phrase.trim();
    onChange((now) => withWakePhrase(now, added));
    onPhraseChange("");
    if (added === "" || draft.wakePhrases.includes(added) || !speechApi) return;
    latest.current += 1;
    const asked = latest.current;
    setTried({ phrase: added, suggestions: "asking" });
    speechApi.tryWakePhrase(added, draft.language).then(
      (suggestions) => {
        if (latest.current === asked) setTried({ phrase: added, suggestions });
      },
      // Suggestions are a help: without a speech engine there are none.
      () => {
        if (latest.current === asked) setTried(undefined);
      },
    );
  };

  const spellings = draft.wakePhrases.flatMap((one) =>
    (draft.otherSpellings[one] ?? []).map((spelling) => ({
      phrase: one,
      spelling,
    })),
  );
  const offered =
    tried && draft.wakePhrases.includes(tried.phrase) ? tried : undefined;
  const suggestions =
    offered && offered.suggestions !== "asking"
      ? offered.suggestions.filter(
          (one) => !(draft.otherSpellings[offered.phrase] ?? []).includes(one),
        )
      : [];

  return (
    <SettingsField label="Wake phrases">
      <div className="flex flex-wrap gap-2">
        {draft.wakePhrases.map((one) => (
          <Chip key={one}>
            {one}
            <RemoveButton
              label={`Remove ${one}`}
              onClick={() => onChange((now) => withoutWakePhrase(now, one))}
            />
          </Chip>
        ))}
      </div>
      {spellings.length > 0 ? (
        <div className="flex flex-wrap items-center gap-2">
          <span className="type-caption text-text-3">Also listens for</span>
          {spellings.map((one) => (
            <Chip key={`${one.phrase}\n${one.spelling}`}>
              {one.spelling}
              <RemoveButton
                label={`Remove ${one.spelling}`}
                onClick={() =>
                  onChange((now) =>
                    withoutSpelling(now, one.phrase, one.spelling),
                  )
                }
              />
            </Chip>
          ))}
        </div>
      ) : null}
      {offered?.suggestions === "asking" ? (
        <span role="status" className="type-caption text-text-3">
          Trying how “{offered.phrase}” is heard…
        </span>
      ) : null}
      {offered && suggestions.length > 0 ? (
        <div className="flex flex-wrap items-center gap-2">
          <span className="type-caption text-text-3">
            “{offered.phrase}” is sometimes heard as
          </span>
          {suggestions.map((one) => (
            <Button
              key={one}
              size="small"
              aria-label={`Also listen for ${one}`}
              onClick={() =>
                onChange((now) => withSpelling(now, offered.phrase, one))
              }
            >
              <Icon icon={Plus} small />
              {one}
            </Button>
          ))}
        </div>
      ) : null}
      <div className="flex items-end gap-2">
        <Field
          className="flex-1"
          aria-label="New wake phrase"
          placeholder="Hey Juno"
          value={phrase}
          onValueChange={onPhraseChange}
          onKeyDown={(event) => {
            if (event.key === "Enter") add();
          }}
        />
        <Button onClick={add}>Add</Button>
      </div>
    </SettingsField>
  );
}

function RemoveButton(props: { label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={props.label}
      className="flex cursor-pointer border-0 bg-transparent p-0 text-inherit"
      onClick={props.onClick}
    >
      <Icon icon={X} small />
    </button>
  );
}
