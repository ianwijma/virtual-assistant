import {
  type AccentChoice,
  type AccentColours,
  AccentPicker,
  Banner,
  Button,
  ColourWheel,
  mainColour,
  PageHead,
  readyPairs,
  SaveBar,
  SettingsGroup,
  secondColour,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { PeopleApi, StoredAccent } from "./api";

const BUILT_IN_FALLBACK: AccentChoice = { kind: "accent", accent: "tide" };

// The hues of a colour made by the wheel; the wheel's start when they cannot be read.
function huesOf(colors: AccentColours | undefined): [number, number] {
  const main = colors && /oklch\(\.58 \.19 (\d+)/.exec(colors[0]);
  const second = colors && /oklch\(\.80 \.14 (\d+)/.exec(colors[1]);
  return [main ? Number(main[1]) : 5, second ? Number(second[1]) : 75];
}

function shuffled(pairs: AccentColours[]): AccentColours[] {
  const copy = [...pairs];
  for (let at = copy.length - 1; at > 0; at--) {
    const other = Math.floor(Math.random() * (at + 1));
    [copy[at], copy[other]] = [copy[other], copy[at]];
  }
  return copy;
}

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
  const [pairs, setPairs] = useState(readyPairs);
  const savedOwn = current?.name === "own" ? current.colors : undefined;
  const [own, setOwn] = useState<AccentColours | undefined>(savedOwn);
  const [wheelOpen, setWheelOpen] = useState(false);
  const [hues, setHues] = useState(() => huesOf(savedOwn));
  const [saving, setSaving] = useState(false);

  // The wheel makes the person's own colours and chooses them.
  const makeOwn = (next: [number, number]) => {
    const colors: AccentColours = [mainColour(next[0]), secondColour(next[1])];
    setHues(next);
    setOwn(colors);
    setFollowing(false);
    setChoice({ kind: "own", colors });
  };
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
          pairs={pairs}
          ownColors={own}
          onShuffle={() => setPairs(shuffled(readyPairs))}
          onMakeOwn={() => {
            setWheelOpen(true);
            if (!own) makeOwn(hues);
          }}
          previewDevices={[]}
        />
        {wheelOpen ? (
          <ColourWheel
            mainHue={hues[0]}
            onMainHueChange={(hue) => makeOwn([hue, hues[1]])}
            secondHue={hues[1]}
            onSecondHueChange={(hue) => makeOwn([hues[0], hue])}
            hint
          />
        ) : null}
      </SettingsGroup>
      <SaveBar
        className="sticky bottom-0"
        changeCount={changed ? 1 : 0}
        saving={saving}
        onDiscard={() => {
          setFollowing(current === undefined);
          setChoice(choiceOf(current));
          setProblem("");
          setOwn(savedOwn);
          setHues(huesOf(savedOwn));
          setWheelOpen(false);
        }}
        onSave={save}
      />
    </>
  );
}
