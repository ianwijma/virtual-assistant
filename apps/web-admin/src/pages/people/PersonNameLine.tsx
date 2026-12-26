import { Field, SettingsLine } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";

/** Before a person's id: the name of their unsaved name, kept for the tab. */
const NAME_FORMS = "panel/people/name/";

/** The name of a person as a line of a settings group, saved with the Save bar. */
export function PersonNameLine(props: {
  person: string;
  /** The name that is set; "" when none is. */
  savedName: string;
  /** What is shown for the person while no name is set. */
  standIn: string;
  readOnly?: boolean;
  /** Saves the name; the caller then gives the new `savedName`. */
  onSave: (name: string) => Promise<void>;
}) {
  const { person, savedName, standIn, readOnly, onSave } = props;
  const formName = NAME_FORMS + person;
  // Undefined: nothing is typed, so the saved name shows.
  const [typed, setTyped] = useState(() => keptTyped<string>(formName));
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  const changed = typed !== undefined && typed.trim() !== savedName;
  useKeptWhileOpen(formName, changed ? typed : undefined);
  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const save = () => {
    const sent = typed;
    if (sent === undefined) return;
    setSaving(true);
    setProblem("");
    onSave(sent.trim()).then(
      () => {
        if (!mounted.current) return;
        setSaving(false);
        // What was typed while it was sent stays.
        setTyped((now) => (now === sent ? undefined : now));
      },
      (error: unknown) => {
        if (!mounted.current) return;
        setSaving(false);
        setProblem(
          error instanceof Error ? error.message : "Something went wrong.",
        );
      },
    );
  };

  return (
    <>
      <SettingsLine>
        <Field
          label="Name"
          autoComplete="off"
          changed={changed}
          readOnly={readOnly}
          placeholder={standIn}
          hint={
            savedName === "" && !changed
              ? `No name is set, so ${standIn} is shown.`
              : undefined
          }
          value={typed ?? savedName}
          onValueChange={setTyped}
        />
      </SettingsLine>
      <PageSaveBar
        problem={problem}
        changeCount={changed ? 1 : 0}
        saving={saving}
        onDiscard={() => {
          setTyped(undefined);
          setProblem("");
        }}
        onSave={save}
      />
    </>
  );
}
