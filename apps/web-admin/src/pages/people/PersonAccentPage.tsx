import {
  type AccentChoice,
  AccentPicker,
  Banner,
  Button,
  PageHead,
  SaveBar,
  SettingsGroup,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { PeopleApi, StoredAccent } from "./api";

const BUILT_IN_FALLBACK: AccentChoice = { kind: "accent", accent: "tide" };

function choiceOf(stored: StoredAccent | undefined): AccentChoice {
  if (!stored) return BUILT_IN_FALLBACK;
  return stored.name === "own" && stored.colors
    ? { kind: "own", colors: stored.colors }
    : { kind: "accent", accent: stored.name };
}

function storedOf(choice: AccentChoice): StoredAccent {
  return choice.kind === "accent"
    ? { name: choice.accent }
    : { name: "own", colors: choice.colors };
}

/** A person's accent: follow the household, or their own. Saved with the Save bar. */
export function PersonAccentPage(props: {
  api: PeopleApi;
  person: string;
  name: string;
  /** What the person has now; undefined when they follow the household. */
  current: StoredAccent | undefined;
  /** The accent was saved: undefined when the person now follows the household. */
  onSaved: (accent: StoredAccent | undefined) => void;
  /** Leave without saving. */
  onBack: () => void;
}) {
  const { api, person, name, current, onSaved, onBack } = props;
  const [following, setFollowing] = useState(current === undefined);
  const [choice, setChoice] = useState<AccentChoice>(choiceOf(current));
  const [household, setHousehold] = useState<AccentChoice>(BUILT_IN_FALLBACK);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    // The household's accent is shown beside "Follow the household"; Tide stands in when unread.
    api.readHouseholdAccent().then(
      (found) => {
        if (mounted.current && found) setHousehold(choiceOf(found));
      },
      () => undefined,
    );
    return () => {
      mounted.current = false;
    };
  }, [api]);

  const changed =
    following !== (current === undefined) ||
    (!following &&
      JSON.stringify(storedOf(choice)) !==
        JSON.stringify(current ?? storedOf(BUILT_IN_FALLBACK)));

  const save = () => {
    const next = following ? undefined : storedOf(choice);
    setSaving(true);
    setProblem("");
    api.writeAccent(person, next).then(
      () => {
        if (!mounted.current) return;
        setSaving(false);
        onSaved(next);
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
      <PageHead
        path={["People", name, "Accent"]}
        title="Accent"
        sentence="Only this person. Their own accent shows on any device that recognises them."
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      <div>
        <Button kind="quiet" onClick={onBack}>
          Back to {name}
        </Button>
      </div>
      <SettingsGroup heading="Accent">
        <AccentPicker
          label="Accent"
          changed={changed}
          value={choice}
          onValueChange={setChoice}
          household={household}
          following={following}
          onFollowingChange={setFollowing}
          ownDescription="Set for this person"
          ownColors={choice.kind === "own" ? choice.colors : undefined}
          previewDevices={[]}
        />
      </SettingsGroup>
      <SaveBar
        className="sticky bottom-0"
        changeCount={changed ? 1 : 0}
        saving={saving}
        onDiscard={() => {
          setFollowing(current === undefined);
          setChoice(choiceOf(current));
          setProblem("");
        }}
        onSave={save}
      />
    </>
  );
}
