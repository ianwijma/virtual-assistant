import { Plus, X } from "@heem/assets/icons";
import type { AboutYou, PersonDetails, RememberedFact } from "@heem/bridge";
import {
  Banner,
  Button,
  Field,
  Icon,
  PageHead,
  Row,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import { ABOUT_YOU_DESTINATION } from "../member/destinations";
import { type AboutYouApi, LONGEST_FACT, MOST_FACTS } from "./api";
import { FactSheet, type OpenFact } from "./FactSheet";

/** The name of the unsaved fields, kept for the tab. */
const ABOUT_YOU_FORM = "panel/about-you";

export const ABOUT_YOU = ABOUT_YOU_DESTINATION.name;

/** The fields as they are typed: an empty one is not set. */
type Draft = Record<keyof PersonDetails, string>;

const draftOf = (details: PersonDetails): Draft => ({
  called_name: details.called_name ?? "",
  birthday: details.birthday ?? "",
  food_to_avoid: details.food_to_avoid ?? "",
});

const detailsOf = (draft: Draft): PersonDetails => ({
  called_name: draft.called_name.trim() || undefined,
  birthday: draft.birthday || undefined,
  food_to_avoid: draft.food_to_avoid.trim() || undefined,
});

const DRAFT_KEYS = ["called_name", "birthday", "food_to_avoid"] as const;

/** What was typed, with what the page showed as saved then. */
type Kept = { seen: PersonDetails; typed: Partial<Draft> };

const MEANWHILE =
  "Something was added here meanwhile, so this was not saved yet. Look at it, and save again.";

/**
 * What stays typed once the saved fields are others. A field that changed shows
 * what it is now, so typing over an older text never erases an allergy. One that
 * is now what was typed was saved, such as right before the page loaded again.
 */
function stillTyped(
  { seen, typed }: Kept,
  now: PersonDetails,
): { typed: Partial<Draft>; dropped: boolean } {
  const [before, after] = [draftOf(seen), draftOf(now)];
  const isTyped = DRAFT_KEYS.filter(
    (key) => typed[key] !== undefined && typed[key].trim() !== after[key],
  );
  const stays = isTyped.filter((key) => before[key] === after[key]);
  return {
    typed: Object.fromEntries(stays.map((key) => [key, typed[key]])),
    dropped: stays.length < isTyped.length,
  };
}

/** Where a sentence came from, for the line under it. */
export function sourceOf(fact: RememberedFact): string {
  if (!fact.kept_by_assistant) return "You wrote this";
  const day = new Date(fact.kept_at).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
  });
  return `Kept by ${fact.assistant_name ?? "an assistant"} on ${day}`;
}

/**
 * What the assistants know about the person who is signed in. They see, change
 * and remove all of it here. Nobody else has this page of theirs.
 */
export function AboutYouPage(props: { api: AboutYouApi }) {
  const { api } = props;
  const [known, setKnown] = useState<AboutYou>();
  // Only what was typed: the rest shows what is saved.
  const [typed, setTyped] = useState<Partial<Draft>>({});
  // What was typed before the browser loaded the page again.
  const [kept] = useState(() => keptTyped<Kept>(ABOUT_YOU_FORM));
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  const [openFact, setOpenFact] = useState<OpenFact>();
  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    let current = true;
    api.read().then(
      (found) => {
        if (!current) return;
        setKnown(found);
        if (!kept) return;
        const still = stillTyped(kept, found.details);
        setTyped(still.typed);
        if (still.dropped) setProblem(MEANWHILE);
      },
      (error: Error) => current && setProblem(error.message),
    );
    return () => {
      current = false;
    };
  }, [api, kept]);

  const saved = draftOf(known?.details ?? {});
  const changedKeys = DRAFT_KEYS.filter(
    (key) => typed[key] !== undefined && typed[key].trim() !== saved[key],
  );
  useKeptWhileOpen(
    ABOUT_YOU_FORM,
    // Until the page is loaded, what was kept stays kept.
    !known
      ? kept
      : changedKeys.length === 0
        ? undefined
        : { seen: known.details, typed },
  );

  if (!known) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }

  const draft: Draft = { ...saved, ...typed };
  const field = (key: keyof Draft) => ({
    autoComplete: "off",
    changed: changedKeys.includes(key),
    // The answer may hold more than was sent: nothing is typed until it is there.
    disabled: saving,
    value: draft[key],
    onValueChange: (value: string) =>
      setTyped((before) => ({ ...before, [key]: value })),
  });
  /** Shows what is known now, which may hold more than this page changed. */
  const takeNew = (now: AboutYou) => {
    const still = stillTyped({ seen: known.details, typed }, now.details);
    setKnown(now);
    setTyped(still.typed);
    if (still.dropped) setProblem(MEANWHILE);
  };
  const save = () => {
    setSaving(true);
    setProblem("");
    api.saveDetails(known.details, detailsOf(draft)).then(
      ({ isSaved, known: now }) => {
        if (!mounted.current) return;
        setSaving(false);
        if (!isSaved) {
          takeNew(now);
          setProblem(MEANWHILE);
          return;
        }
        setKnown(now);
        setTyped({});
      },
      (error: Error) => {
        if (!mounted.current) return;
        setSaving(false);
        setProblem(error.message);
      },
    );
  };
  const isFull = known.facts.length >= MOST_FACTS;

  return (
    <>
      <PageHead
        title={ABOUT_YOU}
        sentence="Every assistant gets this when it is certain that you are talking. It goes along to the company of the model. Only you see this page. An admin sees how many things there are, and can read what you and an assistant say in the list of requests."
      />
      <SettingsGroup heading="The basics">
        <SettingsLine>
          <Field
            label="What to call you"
            maxLength={LONGEST_FACT}
            hint="Leave it empty to be called by your name."
            {...field("called_name")}
          />
        </SettingsLine>
        <SettingsLine>
          <Field label="Birthday" type="date" {...field("birthday")} />
        </SettingsLine>
        <SettingsLine>
          <Field
            label="What you do not eat"
            maxLength={LONGEST_FACT}
            placeholder="Such as meat, or nuts because of an allergy"
            {...field("food_to_avoid")}
          />
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup
        heading="Good to know"
        sentence="Or say to an assistant: remember that I play chess."
      >
        {known.facts.map((fact) => (
          <Row
            key={fact.fact_id}
            wrapTitle
            title={fact.fact_text}
            description={sourceOf(fact)}
            disabled={saving}
            onClick={() => setOpenFact({ kind: "change", fact })}
            end={
              <Button
                kind="quiet"
                size="small"
                iconOnly
                disabled={saving}
                aria-label={`Remove: ${fact.fact_text}`}
                onClick={() => setOpenFact({ kind: "remove", fact })}
              >
                <Icon icon={X} small />
              </Button>
            }
          />
        ))}
        {isFull ? (
          <Row
            title={`There is room for ${MOST_FACTS} sentences`}
            description="Remove one to add another."
          />
        ) : (
          <Row
            leading={<Icon icon={Plus} />}
            title="Add something"
            disabled={saving}
            onClick={() => setOpenFact({ kind: "add" })}
          />
        )}
      </SettingsGroup>
      <PageSaveBar
        problem={problem}
        changeCount={changedKeys.length}
        saving={saving}
        onDiscard={() => {
          setTyped({});
          setProblem("");
        }}
        onSave={save}
      />
      {openFact ? (
        <FactSheet
          api={api}
          open={openFact}
          onClose={() => setOpenFact(undefined)}
          onDone={(now) => {
            takeNew(now);
            setOpenFact(undefined);
          }}
        />
      ) : null}
    </>
  );
}
