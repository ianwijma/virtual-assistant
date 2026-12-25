import {
  Banner,
  Button,
  List,
  ListColumn,
  Row,
  RowChevron,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useEffect, useState } from "react";
import { keptFormAfter, keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import {
  FeaturePage,
  type PageProps,
  useLeaveGuard,
  type ViewProps,
} from "./FeaturePage";
import type {
  FeaturesInterface,
  PersonRouting,
  RoutingPerson,
  RoutingRule,
} from "./features";
import {
  HOW_WORDS,
  newQuietWindow,
  nextKey,
  QuietHoursSheet,
  RuleSheet,
  whereInWords,
} from "./routingSheets";
import { useDraft } from "./useDraft";
import { WeekPicture } from "./WeekWindows";
import {
  daysInWords,
  hoursInWords,
  type WeekWindow,
  whenInWords,
} from "./weekSchedule";

const FORM_NAME = "features/routing/";
/** What is typed in the open sheet, per person. */
const SHEET_FORM = "features/routing-sheet/";

/** What a sheet is open for. */
type OpenSheet =
  | { kind: "rule"; rule: RoutingRule }
  | { kind: "quiet"; window: WeekWindow };

const isRemoved = (rule: RoutingRule) =>
  rule.where.every((one) => one.targetKind === "removed");

/** One person's routing: rules, quiet hours and the fallback line. */
export function RoutingView({
  draft,
  onChange,
  personKey = "",
}: ViewProps<PersonRouting> & { personKey?: string }) {
  const formName = SHEET_FORM + personKey;
  const [open, setOpen] = useState(() => keptTyped<OpenSheet>(formName));
  useKeptWhileOpen(formName, open);
  const close = () => setOpen(undefined);
  const { rules, quietWindows } = draft;

  const openRule = open?.kind === "rule" ? open.rule : undefined;
  const ruleBefore = rules.find((one) => one.ruleKey === openRule?.ruleKey);
  const openWindow = open?.kind === "quiet" ? open.window : undefined;
  const windowBefore = quietWindows.find(
    (one) => one.windowKey === openWindow?.windowKey,
  );
  const phone = draft.targetChoices.find(
    (one) =>
      one.targetKind === "own-device" &&
      one.targetName === draft.fallbackDeviceName,
  );

  const setRules = (next: RoutingRule[]) => {
    onChange({ ...draft, rules: next });
    close();
  };
  const setQuiet = (next: WeekWindow[]) => {
    onChange({ ...draft, quietWindows: next });
    close();
  };
  return (
    <>
      <SettingsGroup
        heading="Rules"
        sentence="Every rule that matches is used, so one notification can go several ways at once."
      >
        {rules.map((rule) => (
          <Row
            key={rule.ruleKey}
            title={`${rule.what} → ${whereInWords(rule.where)}`}
            wrapTitle
            description={`${whenInWords(rule.windows)} · ${HOW_WORDS[rule.how]}${
              isRemoved(rule)
                ? ". This rule no longer counts: choose where it goes."
                : ""
            }`}
            wrapDescription
            end={<RowChevron />}
            onClick={() => setOpen({ kind: "rule", rule })}
          />
        ))}
        <SettingsLine>
          <div>
            <Button
              size="small"
              onClick={() =>
                setOpen({
                  kind: "rule",
                  rule: {
                    ruleKey: nextKey(rules.map((one) => one.ruleKey)),
                    what: "Everything",
                    windows: [],
                    where: phone ? [phone] : [],
                    how: "sound",
                  },
                })
              }
            >
              Add a rule
            </Button>
          </div>
        </SettingsLine>
      </SettingsGroup>
      <SettingsGroup
        heading="Quiet hours"
        sentence="Notifications wait until these hours end. Timers and alarms still ring."
      >
        {quietWindows.length > 0 ? (
          <SettingsLine>
            <WeekPicture windows={quietWindows} />
          </SettingsLine>
        ) : null}
        {quietWindows.map((window) => (
          <Row
            key={window.windowKey}
            title={daysInWords(window.weekdays)}
            description={hoursInWords(window)}
            end={<RowChevron />}
            onClick={() => setOpen({ kind: "quiet", window })}
          />
        ))}
        <SettingsLine>
          <div>
            <Button
              size="small"
              onClick={() =>
                setOpen({
                  kind: "quiet",
                  window: newQuietWindow(quietWindows),
                })
              }
            >
              Add quiet hours
            </Button>
          </div>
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
      {openRule ? (
        <RuleSheet
          value={openRule}
          isNew={ruleBefore === undefined}
          changed={JSON.stringify(ruleBefore) !== JSON.stringify(openRule)}
          choices={draft.targetChoices}
          onChange={(rule) => setOpen({ kind: "rule", rule })}
          onDone={() => {
            const done = { ...openRule, what: openRule.what.trim() };
            setRules(
              ruleBefore
                ? rules.map((one) => (one === ruleBefore ? done : one))
                : [...rules, done],
            );
          }}
          onRemove={() => setRules(rules.filter((one) => one !== ruleBefore))}
          onClose={close}
        />
      ) : null}
      {openWindow ? (
        <QuietHoursSheet
          value={openWindow}
          isNew={windowBefore === undefined}
          changed={JSON.stringify(windowBefore) !== JSON.stringify(openWindow)}
          onChange={(window) => setOpen({ kind: "quiet", window })}
          onDone={() =>
            setQuiet(
              windowBefore
                ? quietWindows.map((one) =>
                    one === windowBefore ? openWindow : one,
                  )
                : [...quietWindows, openWindow],
            )
          }
          onRemove={() =>
            setQuiet(quietWindows.filter((one) => one !== windowBefore))
          }
          onClose={close}
        />
      ) : null}
    </>
  );
}

function RoutingBody(
  props: PageProps<FeaturesInterface> & {
    people: RoutingPerson[];
  },
) {
  const { features, people, onUnsavedChanges, askToLeave } = props;
  // After a reload the person with unsaved changes, or an open sheet, is open again.
  const [chosenEmail, setChosenEmail] = useState(() => {
    const unsaved = keptFormAfter(FORM_NAME) ?? keptFormAfter(SHEET_FORM);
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
        {(draft, onChange) => (
          <RoutingView
            key={chosenEmail}
            personKey={chosenEmail}
            draft={draft}
            onChange={onChange}
          />
        )}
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
