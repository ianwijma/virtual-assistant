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
import { useOpenItem } from "../../useOpenItem";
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
  RoutingTarget,
} from "./features";
import {
  HOW_WORDS,
  newQuietWindow,
  newRuleKey,
  QuietHoursSheet,
  RuleSheet,
  ruleContent,
  whatInWords,
  whereInWords,
} from "./routingSheets";
import { useDraft } from "./useDraft";
import { WeekPicture } from "./WeekWindows";
import {
  daysInWords,
  hoursInWords,
  type WeekWindow,
  whenInWords,
  windowContent,
} from "./weekSchedule";

const FORM_NAME = "features/routing/";
/** What is typed in the open sheet, per person. */
const SHEET_FORM = "features/routing-sheet/";

/**
 * What a sheet is open for. `start`: what its form opened with. `before`: the
 * row it was opened from, if any.
 */
type OpenSheet =
  | {
      kind: "rule";
      rule: RoutingRule;
      start: RoutingRule;
      before?: RoutingRule;
    }
  | {
      kind: "quiet";
      window: WeekWindow;
      start: WeekWindow;
      before?: WeekWindow;
    };

const newRule = (phone: RoutingTarget | undefined): RoutingRule => ({
  ruleKey: newRuleKey(),
  what: "everything",
  windows: [],
  where: phone ? [phone] : [],
  how: "sound",
});

/** What to say when the row of an open sheet is not what it was. */
function noticeOf(gone: string, before?: string, now?: string) {
  if (before === undefined || before === now) return undefined;
  return now === undefined
    ? gone
    : "Changed in the meantime. Done replaces it with what is here.";
}

const isSame = (first: unknown, second: unknown) =>
  JSON.stringify(first) === JSON.stringify(second);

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

  const ruleSheet = open?.kind === "rule" ? open : undefined;
  const ruleNow = rules.find((one) => one.ruleKey === ruleSheet?.rule.ruleKey);
  const quietSheet = open?.kind === "quiet" ? open : undefined;
  const windowBefore = quietSheet?.before;
  // A save can give a window another key: then its hours find it.
  const windowNow =
    windowBefore &&
    (quietWindows.find((one) => one.windowKey === windowBefore.windowKey) ??
      quietWindows.find(
        (one) => windowContent(one) === windowContent(windowBefore),
      ));
  const phone = draft.targetChoices.find(
    (one) =>
      one.targetKind === "own-device" &&
      one.targetId === draft.fallbackDeviceId,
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
            title={`${whatInWords(rule.what)} → ${whereInWords(rule.where)}`}
            wrapTitle
            description={`${whenInWords(rule.windows)} · ${HOW_WORDS[rule.how]}${
              isRemoved(rule)
                ? ". This rule no longer counts: choose where it goes."
                : ""
            }`}
            wrapDescription
            end={<RowChevron />}
            onClick={() =>
              setOpen({ kind: "rule", rule, start: rule, before: rule })
            }
          />
        ))}
        <SettingsLine>
          <div>
            <Button
              size="small"
              onClick={() => {
                const rule = newRule(phone);
                setOpen({ kind: "rule", rule, start: rule });
              }}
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
            onClick={() =>
              setOpen({ kind: "quiet", window, start: window, before: window })
            }
          />
        ))}
        <SettingsLine>
          <div>
            <Button
              size="small"
              onClick={() => {
                const window = newQuietWindow(quietWindows);
                setOpen({ kind: "quiet", window, start: window });
              }}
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
              ? `A notification that matches no rule goes to ${draft.fallbackDeviceName}, and to each web app of this person that is open.`
              : "A notification that matches no rule goes to each web app of this person that is open. With none open, it goes only into the history."}
          </span>
        </div>
      </List>
      {ruleSheet ? (
        <RuleSheet
          value={ruleSheet.rule}
          isNew={ruleNow === undefined}
          changed={!isSame(ruleSheet.start, ruleSheet.rule)}
          notice={noticeOf(
            "Removed in the meantime. Done adds this rule again.",
            ruleSheet.before && ruleContent(ruleSheet.before),
            ruleNow && ruleContent(ruleNow),
          )}
          choices={draft.targetChoices}
          onChange={(rule) => setOpen({ ...ruleSheet, rule })}
          onDone={() => {
            const { rule } = ruleSheet;
            const done: RoutingRule =
              rule.what === "everything"
                ? rule
                : {
                    ...rule,
                    what: { sourceName: rule.what.sourceName.trim() },
                  };
            setRules(
              ruleNow
                ? rules.map((one) => (one === ruleNow ? done : one))
                : [...rules, done],
            );
          }}
          onRemove={() => setRules(rules.filter((one) => one !== ruleNow))}
          onClose={close}
        />
      ) : null}
      {quietSheet ? (
        <QuietHoursSheet
          value={quietSheet.window}
          isNew={windowNow === undefined}
          changed={!isSame(quietSheet.start, quietSheet.window)}
          notice={noticeOf(
            "Changed or removed in the meantime. Done adds these hours next to what is there now.",
            windowBefore && windowContent(windowBefore),
            windowNow && windowContent(windowNow),
          )}
          onChange={(window) => setOpen({ ...quietSheet, window })}
          onDone={() => {
            const { window } = quietSheet;
            setQuiet(
              windowNow
                ? quietWindows.map((one) =>
                    one === windowNow
                      ? { ...window, windowKey: one.windowKey }
                      : one,
                  )
                : [
                    ...quietWindows,
                    {
                      ...window,
                      windowKey: newQuietWindow(quietWindows).windowKey,
                    },
                  ],
            );
          }}
          onRemove={() =>
            setQuiet(quietWindows.filter((one) => one !== windowNow))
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
  const [chosenId, setChosenId] = useOpenItem(props);
  // With none chosen: the person with unsaved changes, or an open sheet.
  const [first] = useState(() => {
    const unsaved = keptFormAfter(FORM_NAME) ?? keptFormAfter(SHEET_FORM);
    return people.find((one) => one.personEmail === unsaved) ?? people[0];
  });
  const person = people.find((one) => one.personId === chosenId) ?? first;
  const chosenEmail = person?.personEmail ?? "";
  // The draft is one person's; another person drops it, so ask first.
  const state = useDraft(
    () => features.loadRouting(chosenEmail),
    (draft, base) => features.saveRouting(chosenEmail, draft, base),
    chosenEmail,
    FORM_NAME,
    true,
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
              id: one.personId,
              title: one.personName,
              description: one.personEmail,
            })),
          },
        ]}
        selectedId={person?.personId}
        onSelect={(id) => {
          if (id !== person?.personId) guard.request(() => setChosenId(id));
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
