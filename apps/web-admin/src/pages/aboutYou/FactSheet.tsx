import type { AboutYou, RememberedFact } from "@heem/bridge";
import {
  Banner,
  Button,
  changedNames,
  Field,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { type AboutYouApi, LONGEST_FACT } from "./api";

/** What the sheet is open for. */
export type OpenFact =
  | { kind: "add" }
  | { kind: "change" | "remove"; fact: RememberedFact };

const TITLES = {
  add: "Good to know",
  change: "Good to know",
  remove: "Remove this?",
};

/** One sentence about the person: to add, change or remove it. */
export function FactSheet(props: {
  api: AboutYouApi;
  open: OpenFact;
  onClose: () => void;
  onDone: (known: AboutYou) => void;
}) {
  const { api, open, onClose, onDone } = props;
  const before = open.kind === "add" ? "" : open.fact.fact_text;
  const [text, setText] = useState(before);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // An answer that arrives after the sheet is gone is ignored.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const run = (job: Promise<AboutYou>) => {
    setSaving(true);
    setProblem("");
    job.then(
      (known) => mounted.current && onDone(known),
      (error: Error) => {
        if (!mounted.current) return;
        setSaving(false);
        setProblem(error.message);
      },
    );
  };
  const sentence = text.trim();
  const isRemoving = open.kind === "remove";

  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={onClose}>
        <Sheet
          kind="form"
          title={TITLES[open.kind]}
          onClose={onClose}
          unsaved={
            isRemoving
              ? false
              : changedNames({ Sentence: before }, { Sentence: text })
          }
          save={saving ? "running" : problem ? "failed" : undefined}
          actions={
            <>
              <Button onClick={onClose}>Cancel</Button>
              {open.kind === "remove" ? (
                <Button
                  kind="danger"
                  waiting={saving}
                  onClick={() => run(api.removeFact(open.fact.fact_id))}
                >
                  Remove
                </Button>
              ) : (
                <Button
                  kind="primary"
                  waiting={saving}
                  disabled={sentence === "" || sentence === before}
                  onClick={() =>
                    run(
                      open.kind === "add"
                        ? api.addFact(sentence)
                        : api.changeFact(open.fact.fact_id, sentence),
                    )
                  }
                >
                  Save
                </Button>
              )}
            </>
          }
        >
          {isRemoving ? (
            <p className="type-body m-[0]">
              {before} No assistant knows this any more.
            </p>
          ) : (
            <Field
              multiline
              autoFocus
              label="One sentence about you"
              placeholder="Such as: I work from home on Mondays."
              maxLength={LONGEST_FACT}
              hint={`${text.length} of ${LONGEST_FACT} characters`}
              value={text}
              // It is one line: Enter makes a space.
              onValueChange={(next) => setText(next.replaceAll(/\s*\n/g, " "))}
            />
          )}
          {problem ? <Banner kind="error">{problem}</Banner> : null}
        </Sheet>
      </SheetLayer>
    </div>
  );
}
