import {
  type AccentChoice,
  type AccentColours,
  AccentPicker,
  Banner,
  Button,
  ColourWheel,
  hueOfHex,
  isSamePair,
  lightDarkCss,
  mainColourPair,
  PageHead,
  readyPairs,
  SaveBar,
  SettingsGroup,
  secondColourPair,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { PeopleApi, StoredAccent } from "./api";

const BUILT_IN_FALLBACK: AccentChoice = { kind: "accent", accent: "tide" };

type OwnColours = NonNullable<StoredAccent["colours"]>;

// The hues of a colour made by the wheel; the wheel's start when there is none.
function huesOf(colours: OwnColours | undefined): [number, number] {
  return colours
    ? [hueOfHex(colours.first.light), hueOfHex(colours.second.light)]
    : [5, 75];
}

// The colours after a wheel move: a handle whose hue did not change keeps its stored colour.
export function ownColoursAfter(
  current: OwnColours | undefined,
  hues: [number, number],
  next: [number, number],
): OwnColours {
  return {
    first:
      current && next[0] === hues[0] ? current.first : mainColourPair(next[0]),
    second:
      current && next[1] === hues[1]
        ? current.second
        : secondColourPair(next[1]),
  };
}

// The two colours as CSS, to draw.
function cssOf(colours: OwnColours): AccentColours {
  return [lightDarkCss(colours.first), lightDarkCss(colours.second)];
}

// A stored accent that is a ready pair: the same colour for light and dark.
function readyPairOf(colours: OwnColours): AccentColours | undefined {
  const { first, second } = colours;
  if (first.light !== first.dark || second.light !== second.dark)
    return undefined;
  return readyPairs.find((pair) =>
    isSamePair(pair, [first.light, second.light]),
  );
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
  if (stored.name !== "own" || !stored.colours)
    return { kind: "accent", accent: stored.name };
  const pair = readyPairOf(stored.colours);
  return pair
    ? { kind: "pair", colors: pair }
    : { kind: "own", colors: cssOf(stored.colours) };
}

function storedOf(
  choice: AccentChoice,
  ownColours: OwnColours | undefined,
): StoredAccent {
  if (choice.kind === "accent") return { name: choice.accent };
  if (choice.kind === "own") return { name: "own", colours: ownColours };
  const [first, second] = choice.colors.map((colour) => colour.toLowerCase());
  return {
    name: "own",
    colours: {
      first: { light: first, dark: first },
      second: { light: second, dark: second },
    },
  };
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
  // The colours of an accent of their own, not of a ready pair.
  const savedOwn =
    current?.name === "own" && current.colours && !readyPairOf(current.colours)
      ? current.colours
      : undefined;
  const [ownColours, setOwnColours] = useState<OwnColours | undefined>(
    savedOwn,
  );
  const [wheelOpen, setWheelOpen] = useState(false);
  const [hues, setHues] = useState(() => huesOf(savedOwn));
  const [saving, setSaving] = useState(false);

  // The wheel makes the person's own colours and chooses them.
  const makeOwn = (next: [number, number]) => {
    const colours = ownColoursAfter(ownColours, hues, next);
    setHues(next);
    setOwnColours(colours);
    setFollowing(false);
    setChoice({ kind: "own", colors: cssOf(colours) });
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
      JSON.stringify(storedOf(choice, ownColours)) !==
        JSON.stringify(current ?? storedOf(BUILT_IN_FALLBACK, undefined)));

  const save = () => {
    const next = following ? undefined : storedOf(choice, ownColours);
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
          ownColors={ownColours ? cssOf(ownColours) : undefined}
          onShuffle={() => setPairs(shuffled(readyPairs))}
          onMakeOwn={() => {
            setWheelOpen(true);
            if (!ownColours) makeOwn(hues);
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
          setOwnColours(savedOwn);
          setHues(huesOf(savedOwn));
          setWheelOpen(false);
        }}
        onSave={save}
      />
    </>
  );
}
