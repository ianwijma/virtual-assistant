import {
  Banner,
  Button,
  Chip,
  List,
  ListColumn,
  Segmented,
  Select,
  SettingsField,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { keptFormAfter } from "../../typed/keptTyped";
import {
  FeaturePage,
  type PageProps,
  useLeaveGuard,
  type ViewProps,
} from "./FeaturePage";
import type {
  FeaturesInterface,
  PersonRouting,
  RoutingHow,
  RoutingPerson,
  RoutingRule,
} from "./features";
import { useDraft } from "./useDraft";

const FORM_NAME = "features/routing/";

const HOW_OPTIONS = [
  { value: "silently", label: "Silently" },
  { value: "sound", label: "With a sound" },
  { value: "spoken", label: "Spoken aloud" },
];

const HOUR_OPTIONS = Array.from({ length: 48 }, (_, half) => {
  const hour = String(Math.floor(half / 2)).padStart(2, "0");
  const value = `${hour}:${half % 2 === 0 ? "00" : "30"}`;
  return { value, label: value };
});

/** The half-hour options, plus the stored time when it is between them. */
function hourOptionsWith(time: string) {
  return HOUR_OPTIONS.some((option) => option.value === time)
    ? HOUR_OPTIONS
    : [...HOUR_OPTIONS, { value: time, label: time }].sort((first, second) =>
        first.value.localeCompare(second.value),
      );
}

/** The next free rule key: "rule-4" after "rule-3". */
function nextRuleKey(rules: RoutingRule[]): string {
  const numbers = rules.map((rule) => Number(rule.ruleKey.split("-")[1]) || 0);
  return `rule-${Math.max(0, ...numbers) + 1}`;
}

/** One person's routing: rules, quiet hours and the fallback line. */
export function RoutingView({ draft, onChange }: ViewProps<PersonRouting>) {
  const changeRule = (ruleKey: string, how: RoutingHow) =>
    onChange({
      ...draft,
      rules: draft.rules.map((rule) =>
        rule.ruleKey === ruleKey ? { ...rule, how } : rule,
      ),
    });
  const removeRule = (ruleKey: string) =>
    onChange({
      ...draft,
      rules: draft.rules.filter((rule) => rule.ruleKey !== ruleKey),
    });
  const addRule = () =>
    onChange({
      ...draft,
      rules: [
        ...draft.rules,
        {
          ruleKey: nextRuleKey(draft.rules),
          what: "Everything",
          when: "Always",
          where: [
            { targetKind: "own-devices", targetName: draft.fallbackDeviceName },
          ],
          how: "sound",
        },
      ],
    });
  return (
    <>
      <SettingsGroup
        heading="Rules"
        sentence="Every rule that matches is used, so one notification can go several ways at once."
      >
        {draft.rules.map((rule) => (
          <SettingsLine key={rule.ruleKey}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="type-body-strong">{rule.what}</span>
              <span className="type-label text-text-2">{rule.when}</span>
              {rule.where.map((target) => (
                <Chip key={`${target.targetKind}-${target.targetName}`}>
                  {target.targetName}
                </Chip>
              ))}
              <Button
                kind="quiet"
                size="small"
                className="ml-auto"
                aria-label={`Remove the rule for ${rule.what}`}
                onClick={() => removeRule(rule.ruleKey)}
              >
                Remove
              </Button>
            </div>
            <SettingsField label="How it arrives">
              <Segmented
                aria-label={`How ${rule.what} arrives`}
                options={HOW_OPTIONS}
                value={rule.how}
                onValueChange={(how) =>
                  changeRule(rule.ruleKey, how as RoutingHow)
                }
              />
            </SettingsField>
          </SettingsLine>
        ))}
        <SettingsLine>
          <div>
            <Button size="small" onClick={addRule}>
              Add a rule
            </Button>
          </div>
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup
        heading="Quiet hours"
        sentence="Notifications for this person's devices wait until the quiet hours end."
      >
        <SettingsLine>
          <Select
            label="From"
            options={hourOptionsWith(draft.quietFrom)}
            value={draft.quietFrom}
            onValueChange={(quietFrom) => onChange({ ...draft, quietFrom })}
          />
        </SettingsLine>
        <SettingsLine>
          <Select
            label="To"
            options={hourOptionsWith(draft.quietTo)}
            value={draft.quietTo}
            onValueChange={(quietTo) => onChange({ ...draft, quietTo })}
          />
        </SettingsLine>
      </SettingsGroup>
      <List kind="inset">
        {/* A row cuts a long line short; this sentence wraps on a phone. */}
        <div className="flex flex-col px-pad py-2">
          <span className="type-body-strong">When no rule matches</span>
          <span className="type-label text-text-2">
            {draft.fallbackDeviceName
              ? `A notification that matches no rule goes to ${draft.fallbackDeviceName}.`
              : "A notification that matches no rule goes only into the history."}
          </span>
        </div>
      </List>
    </>
  );
}

function RoutingBody(
  props: PageProps<FeaturesInterface> & {
    people: RoutingPerson[];
  },
) {
  const { features, people, onUnsavedChanges, askToLeave } = props;
  // After a reload the person with unsaved changes is open again.
  const [chosenEmail, setChosenEmail] = useState(() => {
    const unsaved = keptFormAfter(FORM_NAME);
    const first = people.find((one) => one.personEmail === unsaved);
    return (first ?? people[0])?.personEmail ?? "";
  });
  const person = people.find((one) => one.personEmail === chosenEmail);
  // The draft is one person's; another person drops it, so ask first.
  const state = useDraft(
    () => features.loadRouting(chosenEmail),
    (routing) => features.saveRouting(chosenEmail, routing),
    chosenEmail,
    FORM_NAME,
  );
  const guard = useLeaveGuard(
    state,
    [person ? `${person.personName}'s routing` : "The routing"],
    askToLeave,
  );
  return (
    // At the width of a phone (the frame's 599 px) the list stacks above the page.
    <div className="relative flex min-w-0 gap-4 max-[599px]:flex-col">
      <ListColumn
        className="max-[599px]:max-h-[240px] max-[599px]:w-full"
        title="People"
        groups={[
          {
            id: "people",
            items: people.map((one) => ({
              id: one.personEmail,
              title: one.personName,
              description: one.personEmail,
            })),
          },
        ]}
        selectedId={chosenEmail}
        onSelect={(email) => {
          if (email !== chosenEmail) {
            guard.request(() => setChosenEmail(email));
          }
        }}
      />
      <FeaturePage
        path={["Notifications", person?.personName ?? ""]}
        title={person?.personName ?? ""}
        sentence="Where this person's notifications go, and when they wait."
        state={state}
        onUnsavedChanges={onUnsavedChanges}
      >
        {(draft, onChange) => <RoutingView draft={draft} onChange={onChange} />}
      </FeaturePage>
      {guard.sheet}
    </div>
  );
}

/** Notification routing: pick a person, then change their rules. */
export function RoutingPage(props: PageProps<FeaturesInterface>) {
  const { features } = props;
  const [people, setPeople] = useState<RoutingPerson[]>();
  const [problem, setProblem] = useState("");
  useEffect(() => {
    features
      .listRoutingPeople()
      .then(setPeople, (error: unknown) =>
        setProblem(
          error instanceof Error
            ? error.message
            : "Could not load the people. Try again.",
        ),
      );
  }, [features]);
  if (problem) return <Banner kind="error">{problem}</Banner>;
  if (people === undefined) return null;
  if (people.length === 0) {
    return <p className="type-body text-text-2">No people yet.</p>;
  }
  return <RoutingBody {...props} people={people} />;
}
