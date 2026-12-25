import {
  Banner,
  Button,
  ChoiceChip,
  Field,
  LeaveSheetLayer,
  Row,
  RowChevron,
  Segmented,
  SettingsField,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { type ReactNode, useState } from "react";
import type {
  RoutingHow,
  RoutingRule,
  RoutingTarget,
  RuleWhat,
} from "./features";
import { WindowFields } from "./WeekWindows";
import { WEEK, type WeekWindow, windowContent } from "./weekSchedule";

// The two sheets of the routing page: one rule, and one window of quiet hours.
// Done puts the change in the page's draft; the page's Save stores it.

export const HOW_WORDS: Record<RoutingHow, string> = {
  silently: "Silently",
  sound: "With a sound",
  spoken: "Spoken aloud",
};
const HOW_OPTIONS = Object.entries(HOW_WORDS).map(([value, label]) => ({
  value,
  label,
}));
const WHEN_OPTIONS = [
  { value: "always", label: "Always" },
  { value: "times", label: "At set times" },
];
type WhatKind = "Everything" | "Email" | "Other";
const WHAT_OPTIONS = ["Everything", "Email", "Other"].map((value) => ({
  value,
  label: value,
}));
/** The name the server gives the notification of a new email. */
const EMAIL_SOURCE = "email";

const WORK_HOURS = { startMinute: 9 * 60, endMinute: 17 * 60 };
const NIGHT_HOURS = { startMinute: 22 * 60, endMinute: 7 * 60 };

/** A rule keeps this id on the server, so a save that is sent twice adds it once. */
export function newRuleKey(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(12));
  return `rule-${Array.from(bytes, (one) => one.toString(16).padStart(2, "0")).join("")}`;
}

/** The next free key: "new-4" after "new-3". */
function nextKey(keys: readonly string[]): string {
  const numbers = keys.map((key) => Number(/^new-(\d+)$/.exec(key)?.[1] ?? 0));
  return `new-${Math.max(0, ...numbers) + 1}`;
}

const newWindow = (
  windows: readonly WeekWindow[],
  weekdays: WeekWindow["weekdays"],
  hours: Pick<WeekWindow, "startMinute" | "endMinute">,
): WeekWindow => ({
  windowKey: nextKey(windows.map((one) => one.windowKey)),
  weekdays,
  ...hours,
});

export const newQuietWindow = (windows: readonly WeekWindow[]) =>
  newWindow(
    windows,
    WEEK.map((one) => one.day),
    NIGHT_HOURS,
  );

const newRuleTime = (windows: readonly WeekWindow[]) =>
  newWindow(
    windows,
    WEEK.slice(0, 5).map((one) => one.day),
    WORK_HOURS,
  );

/**
 * A form sheet over the panel. A touch outside, or Esc, asks first when
 * something changed.
 */
function EditSheet({
  title,
  changed,
  notice,
  ready,
  onDone,
  onRemove,
  onClose,
  children,
}: {
  title: string;
  changed: boolean;
  notice?: string;
  /** Everything it needs is filled in. */
  ready: boolean;
  onDone: () => void;
  /** Absent for a new one. */
  onRemove?: () => void;
  onClose: () => void;
  children: ReactNode;
}) {
  const [asking, setAsking] = useState(false);
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={() => (changed ? setAsking(true) : onClose())}>
        <Sheet
          kind="form"
          title={title}
          // Glass on glass does not blur: an open list needs a solid ground.
          className="[&_[role=listbox]]:bg-glass-solid!"
          onClose={onClose}
          actions={
            <>
              {onRemove ? (
                <Button kind="quiet" onClick={onRemove}>
                  Remove
                </Button>
              ) : null}
              <Button kind="primary" disabled={!ready} onClick={onDone}>
                Done
              </Button>
            </>
          }
        >
          {notice ? <Banner kind="warning">{notice}</Banner> : null}
          {children}
        </Sheet>
      </SheetLayer>
      {asking ? (
        <LeaveSheetLayer
          changes={[title]}
          onSave={() => (ready ? onDone() : setAsking(false))}
          onDiscard={onClose}
          onStay={() => setAsking(false)}
        />
      ) : null}
    </div>
  );
}

type EditProps<T> = {
  value: T;
  /** It is not in the draft yet. */
  isNew: boolean;
  changed: boolean;
  /** Says that it was changed or removed while the sheet was open. */
  notice?: string;
  onChange: (value: T) => void;
  onDone: () => void;
  onRemove: () => void;
  onClose: () => void;
};

/** One window of the quiet hours. */
export function QuietHoursSheet({
  value,
  isNew,
  changed,
  notice,
  onChange,
  onDone,
  onRemove,
  onClose,
}: EditProps<WeekWindow>) {
  return (
    <EditSheet
      title="Quiet hours"
      changed={changed}
      notice={notice}
      ready={value.weekdays.length > 0}
      onDone={onDone}
      onRemove={isNew ? undefined : onRemove}
      onClose={onClose}
    >
      <WindowFields window={value} usual={NIGHT_HOURS} onChange={onChange} />
    </EditSheet>
  );
}

const sameTarget = (first: RoutingTarget, second: RoutingTarget) =>
  first.targetId === second.targetId && first.targetKind === second.targetKind;

/** What a rule is for, in words. The server's own names are in small letters. */
export function whatInWords(what: RuleWhat): string {
  if (what === "everything") return "Everything";
  const name =
    what.sourceName.charAt(0).toUpperCase() + what.sourceName.slice(1);
  return name.toLowerCase() === "everything" ? `The app ${name}` : name;
}

/** What a rule says, as text: the same for two that do the same. */
export const ruleContent = (rule: RoutingRule) =>
  JSON.stringify([
    rule.what === "everything" ? null : rule.what.sourceName.toLowerCase(),
    rule.windows.map(windowContent).sort(),
    rule.where.map((one) => [one.targetKind, one.targetId]),
    rule.how,
  ]);

/** Where a rule sends, in words. */
export const whereInWords = (where: readonly RoutingTarget[]) =>
  where.map((one) => one.targetName).join(", ") || "Nowhere";

/** One rule: what, where, when and how. */
export function RuleSheet({
  value,
  isNew,
  changed,
  notice,
  choices,
  onChange,
  onDone,
  onRemove,
  onClose,
}: EditProps<RoutingRule> & { choices: readonly RoutingTarget[] }) {
  const [choosing, setChoosing] = useState(value.where.length === 0);
  const { what, windows, where } = value;
  // The kind is apart from the name: "Email Studio" is typed past "Email".
  const [kind, setKind] = useState<WhatKind>(() =>
    what === "everything"
      ? "Everything"
      : what.sourceName.toLowerCase() === EMAIL_SOURCE
        ? "Email"
        : "Other",
  );
  // What the rule sends to now stays a choice, also when it is gone.
  const [first] = useState(where);
  const targets = [
    ...choices,
    ...first.filter((one) => !choices.some((other) => sameTarget(one, other))),
  ];
  const setWindows = (next: WeekWindow[]) =>
    onChange({ ...value, windows: next });
  return (
    <EditSheet
      title="Rule"
      changed={changed}
      ready={
        (what === "everything" || what.sourceName.trim() !== "") &&
        where.length > 0 &&
        windows.every((one) => one.weekdays.length > 0)
      }
      notice={notice}
      onDone={onDone}
      onRemove={isNew ? undefined : onRemove}
      onClose={onClose}
    >
      <SettingsField label="What">
        <Segmented
          aria-label="What"
          options={WHAT_OPTIONS}
          value={kind}
          onValueChange={(next) => {
            setKind(next as WhatKind);
            onChange({
              ...value,
              what:
                next === "Everything"
                  ? "everything"
                  : { sourceName: next === "Email" ? EMAIL_SOURCE : "" },
            });
          }}
        />
      </SettingsField>
      {kind === "Other" && what !== "everything" ? (
        <Field
          label="Name of the app"
          placeholder="Signal"
          autoComplete="off"
          value={what.sourceName}
          onValueChange={(sourceName) =>
            onChange({ ...value, what: { sourceName } })
          }
        />
      ) : null}
      <SettingsField label="Where">
        <Row
          title={whereInWords(where)}
          wrapTitle
          end={<RowChevron />}
          aria-label={`Where: ${whereInWords(where)}`}
          aria-expanded={choosing}
          onClick={() => setChoosing(!choosing)}
        />
        {choosing ? (
          <div className="flex flex-wrap gap-2">
            {targets.map((target) => {
              const chosen = where.some((one) => sameTarget(one, target));
              return (
                <ChoiceChip
                  key={`${target.targetKind}-${target.targetId}`}
                  chosen={chosen}
                  onClick={() =>
                    onChange({
                      ...value,
                      where: chosen
                        ? where.filter((one) => !sameTarget(one, target))
                        : [...where, target],
                    })
                  }
                >
                  {target.targetName}
                </ChoiceChip>
              );
            })}
          </div>
        ) : null}
      </SettingsField>
      <SettingsField label="When it holds">
        <Segmented
          aria-label="When it holds"
          options={WHEN_OPTIONS}
          value={windows.length === 0 ? "always" : "times"}
          onValueChange={(when) =>
            setWindows(when === "always" ? [] : [newRuleTime([])])
          }
        />
      </SettingsField>
      {windows.map((window) => (
        <div key={window.windowKey} className="flex flex-col gap-3">
          <WindowFields
            window={window}
            usual={WORK_HOURS}
            onChange={(next) =>
              setWindows(windows.map((one) => (one === window ? next : one)))
            }
          />
          {windows.length > 1 ? (
            <div>
              <Button
                kind="quiet"
                size="small"
                onClick={() =>
                  setWindows(windows.filter((one) => one !== window))
                }
              >
                Remove this time
              </Button>
            </div>
          ) : null}
        </div>
      ))}
      {windows.length > 0 ? (
        <div>
          <Button
            size="small"
            onClick={() => setWindows([...windows, newRuleTime(windows)])}
          >
            Add a time
          </Button>
        </div>
      ) : null}
      <SettingsField label="How it arrives">
        <Segmented
          aria-label="How it arrives"
          options={HOW_OPTIONS}
          value={value.how}
          onValueChange={(how) =>
            onChange({ ...value, how: how as RoutingHow })
          }
        />
      </SettingsField>
    </EditSheet>
  );
}
