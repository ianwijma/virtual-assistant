import {
  Button,
  Chip,
  List,
  ListColumn,
  Row,
  Segmented,
  Select,
  SettingsField,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { FeaturePage, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  PersonRouting,
  RoutingHow,
  RoutingPerson,
  RoutingRule,
} from "./features";
import { useDraft } from "./useDraft";

const HOW_OPTIONS = [
  { value: "silently", label: "Silently" },
  { value: "sound", label: "With a sound" },
  { value: "spoken", label: "Spoken aloud" },
];

const HOUR_OPTIONS = Array.from({ length: 24 }, (_, hour) => {
  const value = `${String(hour).padStart(2, "0")}:00`;
  return { value, label: value };
});

/** The hour options, plus the stored time when it is not on the hour. */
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
        <Row
          title="When no rule matches"
          description={`A notification that matches no rule goes to ${draft.personName}'s phone.`}
        />
      </List>
    </>
  );
}

function RoutingEditor(props: {
  features: FeaturesInterface;
  person: RoutingPerson;
}) {
  const { features, person } = props;
  const state = useDraft(
    () => features.loadRouting(person.personEmail),
    (routing) => features.saveRouting(person.personEmail, routing),
  );
  return (
    <FeaturePage
      path={["Notifications", person.personName]}
      title={person.personName}
      sentence="Where this person's notifications go, and when they wait."
      state={state}
    >
      {(draft, onChange) => <RoutingView draft={draft} onChange={onChange} />}
    </FeaturePage>
  );
}

/** Notification routing: pick a person, then change their rules. */
export function RoutingPage(props: { features: FeaturesInterface }) {
  const { features } = props;
  const [people, setPeople] = useState<RoutingPerson[]>([]);
  const [chosenEmail, setChosenEmail] = useState<string>();
  useEffect(() => {
    features.listRoutingPeople().then((listed) => {
      setPeople(listed);
      setChosenEmail((now) => now ?? listed[0]?.personEmail);
    });
  }, [features]);
  const person = people.find((one) => one.personEmail === chosenEmail);
  return (
    <div className="flex min-w-0 gap-4">
      <ListColumn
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
        onSelect={setChosenEmail}
      />
      {person ? (
        <RoutingEditor
          key={person.personEmail}
          features={features}
          person={person}
        />
      ) : null}
    </div>
  );
}
