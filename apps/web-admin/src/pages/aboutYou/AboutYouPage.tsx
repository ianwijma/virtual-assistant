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
  const [typed, setTyped] = useState<Partial<Draft>>(
    () => keptTyped<Partial<Draft>>(ABOUT_YOU_FORM) ?? {},
  );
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
      (found) => current && setKnown(found),
      (error: Error) => current && setProblem(error.message),
    );
    return () => {
      current = false;
    };
  }, [api]);

  const saved = draftOf(known?.details ?? {});
  const changedKeys = DRAFT_KEYS.filter(
    (key) => typed[key] !== undefined && typed[key].trim() !== saved[key],
  );
  useKeptWhileOpen(
    ABOUT_YOU_FORM,
    // Until the page is loaded, what was kept stays kept.
    known && changedKeys.length === 0 ? undefined : typed,
  );

  if (!known) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }

  const draft: Draft = { ...saved, ...typed };
  const field = (key: keyof Draft) => ({
    autoComplete: "off",
    changed: changedKeys.includes(key),
    value: draft[key],
    onValueChange: (value: string) =>
      setTyped((before) => ({ ...before, [key]: value })),
  });
  const save = () => {
    const sent = typed;
    setSaving(true);
    setProblem("");
    api.saveDetails(detailsOf(draft)).then(
      (now) => {
        if (!mounted.current) return;
        setSaving(false);
        setKnown(now);
        // What was typed while it was sent stays.
        setTyped((before) => (before === sent ? {} : before));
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
        sentence="Every assistant gets this when it is certain that you are talking. It goes along to the company of the model. Only you see it here. An admin sees how many things there are."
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
            onClick={() => setOpenFact({ kind: "change", fact })}
            end={
              <Button
                kind="quiet"
                size="small"
                iconOnly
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
            setKnown(now);
            setOpenFact(undefined);
          }}
        />
      ) : null}
    </>
  );
}
