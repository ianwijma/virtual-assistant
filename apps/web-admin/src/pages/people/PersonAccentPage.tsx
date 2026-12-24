import { AccentChooser, isSameAccent, type StoredAccent } from "@heem/screens";
import { Banner, Button, PageHead, SaveBar, SettingsGroup } from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { PeopleApi } from "./api";

const BUILT_IN_FALLBACK: StoredAccent = { name: "tide" };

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
  const [value, setValue] = useState(current ?? BUILT_IN_FALLBACK);
  const [household, setHousehold] = useState(BUILT_IN_FALLBACK);
  // Raised by Discard, so the chooser starts again from what is saved.
  const [discards, setDiscards] = useState(0);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    // The household's accent is shown beside "Follow the household"; Tide stands in when unread.
    api.readHouseholdAccent().then(
      (found) => {
        if (mounted.current && found) setHousehold(found);
      },
      () => undefined,
    );
    return () => {
      mounted.current = false;
    };
  }, [api]);

  const changed =
    following !== (current === undefined) ||
    (!following && !isSameAccent(value, current ?? BUILT_IN_FALLBACK));

  const save = () => {
    const next = following ? undefined : value;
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
        <AccentChooser
          key={discards}
          label="Accent"
          changed={changed}
          value={value}
          onValueChange={setValue}
          household={household}
          following={following}
          onFollowingChange={setFollowing}
          ownDescription="Set for this person"
          // As it was: this page does not check a person's own colours yet.
          readable
          previewDevices={[]}
        />
      </SettingsGroup>
      <SaveBar
        className="sticky bottom-0"
        changeCount={changed ? 1 : 0}
        saving={saving}
        onDiscard={() => {
          setFollowing(current === undefined);
          setValue(current ?? BUILT_IN_FALLBACK);
          setProblem("");
          setDiscards((count) => count + 1);
        }}
        onSave={save}
      />
    </>
  );
}
