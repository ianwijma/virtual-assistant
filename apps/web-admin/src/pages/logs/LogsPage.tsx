import { Sparkle, Warning } from "@heem/assets/icons";
import type {
  AdminAccessEntry,
  LogFilter,
  LogPagePosition,
  RequestTimelineEntry,
  SettingChangeLogEntry,
  SummoningDecisionEntry,
} from "@heem/bridge";
import {
  type AuditDay,
  AuditFilters,
  AuditLog,
  BackLink,
  Banner,
  EmptyLine,
  Label,
  List,
  Menu,
  MenuItem,
  PageHead,
  RequestPage,
  type RequestPageStep,
  RequestRow,
  Row,
} from "@heem/ui";
import { useEffect, useId, useRef, useState } from "react";
import { type OpenItemProps, useOpenItem } from "../../useOpenItem";
import { nameAndEmail } from "../member/memberCalls";
import type { LogsApi } from "./api";
import {
  type CustomRange,
  filterOf,
  groupByDay,
  positionOf,
  rangeLabel,
  SETTING_KINDS,
  type SettingScope,
  scoreText,
  screenLabel,
  screensByStep,
  secondsLabel,
  stepsOf,
  TIME_RANGES,
  type TimeRange,
  timeLabel,
  toolStepsOf,
  valueText,
  whoAsked,
} from "./rows";

export type LogsView = "requests" | "summoning" | "access" | "audit";

const TITLES: Record<LogsView, string> = {
  requests: "Requests",
  summoning: "Summoning",
  access: "Admin access",
  audit: "Audit",
};

const SENTENCES: Record<LogsView, string> = {
  requests: "Every request, step by step.",
  summoning: "Why a device woke or not.",
  access: "Admins who read others' things.",
  audit: "Every change of a setting.",
};

type Loaded = { olderEntriesExist: boolean } & (
  | { view: "requests"; rows: RequestTimelineEntry[] }
  | { view: "summoning"; rows: SummoningDecisionEntry[] }
  | { view: "access"; rows: AdminAccessEntry[] }
  | { view: "audit"; rows: SettingChangeLogEntry[] }
);

/** What the chips ask for. The kind of thing is for the audit log only. */
type FilterUsed = { filter: LogFilter; settingScope?: SettingScope };

/** One page of the view, from the entries older than `before` when given. */
function fetchPage(
  api: LogsApi,
  view: LogsView,
  { filter, settingScope }: FilterUsed,
  before?: LogPagePosition,
): Promise<Loaded> {
  if (view === "requests") {
    return api
      .listTimelines(filter, before)
      .then((page) => ({ view, ...page }));
  }
  if (view === "summoning") {
    return api
      .listSummoning(filter, before)
      .then((page) => ({ view, ...page }));
  }
  if (view === "access") {
    return api
      .listAdminAccess(filter, before)
      .then((page) => ({ view, ...page }));
  }
  return api
    .listSettingChanges(filter, before, settingScope)
    .then((page) => ({ view, ...page }));
}

/** The position of the last loaded row: where the older page starts. */
function lastPosition(loaded: Loaded): LogPagePosition | undefined {
  if (loaded.view === "requests") {
    const row = loaded.rows[loaded.rows.length - 1];
    return row && positionOf("requests", row);
  }
  if (loaded.view === "summoning") {
    const row = loaded.rows[loaded.rows.length - 1];
    return row && positionOf("summoning", row);
  }
  if (loaded.view === "access") {
    const row = loaded.rows[loaded.rows.length - 1];
    return row && positionOf("access", row);
  }
  const row = loaded.rows[loaded.rows.length - 1];
  return row && positionOf("audit", row);
}

type Named = { id: string; name: string };

const ACCENTS = ["accent-tide", "accent-ember"];

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** A native day picker, drawn like a field. */
function DayInput(props: {
  label: string;
  value: string;
  min?: string;
  max?: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="type-label text-text-2">
        {props.label}
      </label>
      <input
        id={id}
        type="date"
        value={props.value}
        min={props.min || undefined}
        max={props.max || undefined}
        onChange={(event) => props.onChange(event.target.value)}
        className="h-control rounded-md border border-line border-solid bg-control px-3 text-text outline-solid outline-transparent outline-focus outline-offset-focus transition-colors duration-fast ease-standard type-body hover:bg-control-hover focus-within:outline-accent"
      />
    </div>
  );
}

/** One of the four log views: filter chips, then the rows by day. */
export function LogsPage(
  props: { api: LogsApi; view: LogsView } & OpenItemProps,
) {
  const { api, view } = props;
  const [people, setPeople] = useState<(Named & { inChoice: string })[]>([]);
  const [devices, setDevices] = useState<Named[]>([]);
  const [person, setPerson] = useState<string | undefined>();
  const [device, setDevice] = useState<string | undefined>();
  const [settingScope, setSettingScope] = useState<SettingScope | undefined>();
  const [range, setRange] = useState<TimeRange>("Any time");
  const [custom, setCustom] = useState<CustomRange>({ from: "", to: "" });
  const [openChip, setOpenChip] = useState<string | undefined>();
  const [loaded, setLoaded] = useState<Loaded | undefined>();
  const [problem, setProblem] = useState("");
  const [undoing, setUndoing] = useState<ReadonlySet<number>>(new Set());
  const [undoProblem, setUndoProblem] = useState("");
  const [reloadToken, setReloadToken] = useState(0);
  const [openRequest, setOpenRequest] = useOpenItem(props);
  const [loadingMore, setLoadingMore] = useState(false);
  const [sentinel, setSentinel] = useState<HTMLElement | null>(null);
  // Counts the loads of the view and filters; a page reply of an older
  // load is dropped.
  const latest = useRef(0);
  const loadingOlder = useRef(false);
  const filterUsed = useRef<FilterUsed>({ filter: {} });
  const settling = useRef<number[]>([]);

  // The names are for display only; a failure leaves the raw ids.
  useEffect(() => {
    api
      .listPeople()
      .then((listed) =>
        setPeople(
          listed.flatMap((one) =>
            one.id
              ? [
                  {
                    id: one.id,
                    name: one.name,
                    inChoice: nameAndEmail({
                      name: one.savedName,
                      email: one.email,
                    }),
                  },
                ]
              : [],
          ),
        ),
      )
      .catch(() => {});
    api.listDevices().then(setDevices, () => {});
  }, [api]);

  // Another view or filter starts from nothing.
  useEffect(() => {
    setLoaded(undefined);
    setProblem("");
  }, [view, person, device, settingScope, range, custom]);

  // Loads the view. A reply that arrives after the view, a filter or the
  // token changed is dropped, so it never sets state for an old view.
  useEffect(() => {
    let current = true;
    // A new load drops the replies of any older-page request in flight.
    latest.current += 1;
    loadingOlder.current = false;
    setLoadingMore(false);
    const used: FilterUsed = {
      filter: filterOf({ person, device, range, custom }, Date.now()),
      settingScope,
    };
    filterUsed.current = used;
    // The undone entries stay pending until this reload has landed or failed.
    const settle = () => {
      const ids = settling.current;
      settling.current = [];
      if (ids.length === 0) return;
      setUndoing((now) => {
        const next = new Set(now);
        for (const id of ids) next.delete(id);
        return next;
      });
    };
    const done = (next: Loaded) => {
      if (!current) return;
      setLoaded(next);
      setProblem("");
      settle();
    };
    const failed = (error: unknown) => {
      if (!current) return;
      setProblem(messageOf(error));
      settle();
    };
    fetchPage(api, view, used).then(done, failed);
    return () => {
      current = false;
    };
  }, [api, view, person, device, settingScope, range, custom, reloadToken]);

  // The next, older page: only when some exist and none is on its way.
  const loadOlder = () => {
    const have = loaded?.view === view ? loaded : undefined;
    const position = have && lastPosition(have);
    if (!have || !position || !have.olderEntriesExist) return;
    if (loadingOlder.current) return;
    const generation = latest.current;
    loadingOlder.current = true;
    setLoadingMore(true);
    fetchPage(api, have.view, filterUsed.current, position).then(
      (page) => {
        if (generation !== latest.current) return;
        loadingOlder.current = false;
        setLoadingMore(false);
        // Appended only to the very list it was asked from: a reload that
        // landed meanwhile (an undo) replaced it, and then the page is dropped.
        setLoaded((now) =>
          now === have && now.view === page.view
            ? ({
                ...now,
                rows: [...now.rows, ...page.rows],
                olderEntriesExist: page.olderEntriesExist,
              } as Loaded)
            : now,
        );
      },
      () => {
        // Nothing new is shown; the next intersection tries again.
        if (generation !== latest.current) return;
        loadingOlder.current = false;
        setLoadingMore(false);
      },
    );
  };
  const loadOlderNow = useRef(loadOlder);
  loadOlderNow.current = loadOlder;

  // A request opened by its address may be older than the rows that are loaded.
  const listed =
    loaded?.view === "requests"
      ? loaded.rows.find(
          (one) => String(one.request_timeline_id) === openRequest,
        )
      : undefined;
  const [unlisted, setUnlisted] = useState<RequestTimelineEntry>();
  const isUnlisted =
    view === "requests" && loaded?.view === view && !listed && !!openRequest;
  useEffect(() => {
    setUnlisted(undefined);
    const id = Number(openRequest);
    if (!isUnlisted || !Number.isSafeInteger(id)) return;
    let current = true;
    api.getTimeline(id).then(
      (found) => {
        if (current) setUnlisted(found);
      },
      (error: unknown) => {
        if (current) setProblem(messageOf(error));
      },
    );
    return () => {
      current = false;
    };
  }, [api, isUnlisted, openRequest]);

  // Reaching the end of the list loads the older page. Watching again after
  // every page asks again when the end is still in sight.
  const rowCount = loaded?.view === view ? loaded.rows.length : 0;
  useEffect(() => {
    if (!sentinel || typeof IntersectionObserver === "undefined") return;
    const watcher = new IntersectionObserver(
      (seen) => {
        if (seen.some((one) => one.isIntersecting)) loadOlderNow.current();
      },
      { rootMargin: "200px" },
    );
    watcher.observe(sentinel);
    return () => watcher.disconnect();
  }, [sentinel, rowCount]);

  const nameOf = (list: Named[], id: string | undefined, fallback = "") =>
    id === undefined
      ? fallback
      : (list.find((one) => one.id === id)?.name ?? id);
  const personName = (id?: string) => nameOf(people, id, "Unknown");
  const deviceName = (id?: string) => nameOf(devices, id, "Unknown device");

  const clear = () => {
    setPerson(undefined);
    setDevice(undefined);
    setSettingScope(undefined);
    setRange("Any time");
    setCustom({ from: "", to: "" });
    setOpenChip(undefined);
  };

  const filters = [
    {
      name: "Person",
      value:
        person === undefined
          ? undefined
          : people.find((one) => one.id === person)?.inChoice,
    },
    {
      name: "Device",
      value: device === undefined ? undefined : deviceName(device),
    },
    ...(view === "audit"
      ? [
          {
            name: "Kind of thing",
            value: SETTING_KINDS.find((one) => one.scope === settingScope)
              ?.label,
          },
        ]
      : []),
    { name: "Any time", value: rangeLabel(range, custom) },
  ];

  const choices: { label: string; chosen: boolean; pick: () => void }[] =
    openChip === "Person"
      ? [
          {
            label: "Anyone",
            chosen: person === undefined,
            pick: () => setPerson(undefined),
          },
          ...people.map((one) => ({
            label: one.inChoice,
            chosen: person === one.id,
            pick: () => setPerson(one.id),
          })),
        ]
      : openChip === "Device"
        ? [
            {
              label: "Any device",
              chosen: device === undefined,
              pick: () => setDevice(undefined),
            },
            ...devices.map((one) => ({
              label: one.name,
              chosen: device === one.id,
              pick: () => setDevice(one.id),
            })),
          ]
        : openChip === "Kind of thing" && view === "audit"
          ? [
              {
                label: "Anything",
                chosen: settingScope === undefined,
                pick: () => setSettingScope(undefined),
              },
              ...SETTING_KINDS.map((one) => ({
                label: one.label,
                chosen: settingScope === one.scope,
                pick: () => setSettingScope(one.scope),
              })),
            ]
          : openChip === "Any time"
            ? TIME_RANGES.map((one) => ({
                label: one,
                chosen: range === one,
                pick: () => setRange(one),
              }))
            : [];

  const chips = (
    <div className="flex flex-col gap-1">
      <AuditFilters
        filters={filters}
        onFilterOpen={(name) =>
          setOpenChip((now) => (now === name ? undefined : name))
        }
        onClearFilters={clear}
      />
      {openChip && choices.length > 0 ? (
        <Menu
          label={openChip}
          role="listbox"
          className="self-start"
          onClose={() => setOpenChip(undefined)}
        >
          {choices.map((one) => (
            <MenuItem
              key={one.label}
              chosen={one.chosen}
              onSelect={() => {
                one.pick();
                setOpenChip(undefined);
              }}
            >
              {one.label}
            </MenuItem>
          ))}
        </Menu>
      ) : null}
      {range === "Custom range…" ? (
        <div className="flex flex-wrap gap-3 px-3">
          <DayInput
            label="From"
            value={custom.from}
            max={custom.to}
            onChange={(from) => setCustom((now) => ({ ...now, from }))}
          />
          <DayInput
            label="To"
            value={custom.to}
            min={custom.from}
            onChange={(to) => setCustom((now) => ({ ...now, to }))}
          />
        </div>
      ) : null}
    </div>
  );

  const stopUndoing = (settingChangeId: number) =>
    setUndoing((now) => {
      const next = new Set(now);
      next.delete(settingChangeId);
      return next;
    });

  const undo = (settingChangeId: number) => {
    setUndoing((now) => new Set(now).add(settingChangeId));
    setUndoProblem("");
    api.undoSettingChange(settingChangeId).then(
      () => {
        // Pending until the reload has landed; the load effect reads the
        // view and filters that are open now.
        settling.current.push(settingChangeId);
        setReloadToken((token) => token + 1);
      },
      (error: unknown) => {
        stopUndoing(settingChangeId);
        setUndoProblem(messageOf(error));
      },
    );
  };

  const now = Date.now();
  const shown = loaded?.view === view ? loaded : undefined;
  let body = null;

  if (!shown) {
    body = (
      <List kind="inset">
        <EmptyLine>
          {problem ? "The log could not be loaded." : "Loading the log."}
        </EmptyLine>
      </List>
    );
  } else if (shown.rows.length === 0) {
    body = (
      <List kind="inset">
        <EmptyLine>
          {filters.some((one) => one.value !== undefined)
            ? "Nothing matches these filters."
            : "Nothing is logged here yet."}
        </EmptyLine>
      </List>
    );
  } else if (shown.view === "audit") {
    const days: AuditDay[] = groupByDay(
      shown.rows,
      (one) => one.changed_at,
      now,
    ).map((day) => ({
      label: day.label,
      entries: day.entries.map((one) => {
        const by = personName(one.changed_by);
        const index = Math.max(
          0,
          people.findIndex((p) => p.id === one.changed_by),
        );
        const kind = one.undone
          ? "undone"
          : one.undoes_setting_change_id !== undefined
            ? "undo"
            : "change";
        const what =
          one.setting_scope === "household"
            ? `Household ${one.setting_key}`
            : `${one.setting_key} of ${
                one.setting_scope === "device"
                  ? deviceName(one.owner_key)
                  : personName(one.owner_key)
              }`;
        return {
          id: String(one.setting_change_id),
          person: {
            name: by,
            initial: by.charAt(0).toUpperCase(),
            accentClass: ACCENTS[index % ACCENTS.length] ?? "accent-tide",
          },
          what: kind === "undo" ? `${by} undid: ${what}` : what,
          from: valueText(one.old_value),
          to: valueText(one.new_value),
          when: `${by} · ${timeLabel(one.changed_at)}`,
          kind,
          reason: one.undoable ? undefined : one.not_undoable_reason,
          undoing: undoing.has(one.setting_change_id),
          onUndo:
            one.undoable && !one.undone
              ? () => undo(one.setting_change_id)
              : undefined,
        };
      }),
    }));
    body = <AuditLog filters={[]} days={days} className="max-w-none" />;
  } else if (shown.view === "requests") {
    const totals = shown.rows.map(
      (one) => one.steps[one.steps.length - 1]?.at_ms ?? 0,
    );
    const longest = Math.max(1, ...totals);
    body = (
      <>
        {groupByDay(shown.rows, (one) => one.finished_at, now).map((day) => (
          <section key={day.key} className="flex flex-col gap-1">
            <Label kind="day">{day.label}</Label>
            <List kind="inset">
              {day.entries.map((one) => {
                const steps = stepsOf(one.steps);
                const total = one.steps[one.steps.length - 1]?.at_ms ?? 0;
                const slowest = steps.reduce(
                  (best, step, place) =>
                    step.duration > (steps[best]?.duration ?? 0) ? place : best,
                  0,
                );
                return (
                  <RequestRow
                    key={one.request_timeline_id}
                    time={timeLabel(one.finished_at)}
                    who={[
                      whoAsked(one, personName),
                      ...(one.words ? [deviceName(one.device)] : []),
                      ...(one.was_typed ? ["typed"] : []),
                    ].join(" · ")}
                    asked={
                      one.words
                        ? `“${one.words.asked_text}”`
                        : deviceName(one.device)
                    }
                    reply={one.words?.answer_text || undefined}
                    total={secondsLabel(total)}
                    composed={one.screens.length > 0}
                    parts={steps.map((step, place) => ({
                      time: Math.max(step.duration, 1),
                      tone: place === slowest ? "slowest" : "quick",
                    }))}
                    share={total / longest}
                    onClick={() =>
                      setOpenRequest(String(one.request_timeline_id))
                    }
                  />
                );
              })}
            </List>
          </section>
        ))}
      </>
    );
  } else {
    const rows =
      shown.view === "summoning"
        ? groupByDay(shown.rows, (one) => one.decided_at, now).map((day) => ({
            dayKey: day.key,
            label: day.label,
            rows: day.entries.map((one) => ({
              key: one.decision_id,
              title: one.reason_text,
              description: [
                timeLabel(one.decided_at),
                deviceName(one.device),
                ...(one.score ? [scoreText(one.score)] : []),
                `${one.from_state} → ${one.to_state}`,
                ...(one.person ? [personName(one.person)] : []),
                ...(one.assistant ? [one.assistant] : []),
              ].join(" · "),
            })),
          }))
        : groupByDay(shown.rows, (one) => one.accessed_at, now).map((day) => ({
            dayKey: day.key,
            label: day.label,
            rows: day.entries.map((one) => ({
              key: one.admin_access_entry_id,
              title: `${personName(one.admin_person)} ${
                one.access_kind === "read" ? "read" : "changed"
              } ${personName(one.accessed_person)}'s things`,
              description: [
                timeLabel(one.accessed_at),
                one.request_type,
                deviceName(one.admin_device),
              ].join(" · "),
            })),
          }));
    body = (
      <>
        {rows.map((day) => (
          <section key={day.dayKey} className="flex flex-col gap-1">
            <Label kind="day">{day.label}</Label>
            <List kind="inset">
              {day.rows.map((one) => (
                <Row
                  key={one.key}
                  title={one.title}
                  description={one.description}
                />
              ))}
            </List>
          </section>
        ))}
      </>
    );
  }

  const opened = shown?.view === "requests" ? (listed ?? unlisted) : undefined;
  if (opened) {
    const tools = toolStepsOf(opened.tool_calls);
    const total = Math.max(
      opened.steps[opened.steps.length - 1]?.at_ms ?? 0,
      ...tools.map((one) => one.start + one.duration),
    );
    const time = timeLabel(opened.finished_at);
    const who = whoAsked(opened, personName);
    const steps = stepsOf(opened.steps);
    const screens = screensByStep(steps, opened.screens);
    const stepsWithCards: RequestPageStep[] = steps.map((step, place) => {
      const shownNow = screens[place] ?? [];
      return shownNow.length === 0
        ? step
        : {
            ...step,
            noteIcon: <Sparkle aria-hidden />,
            note: <span>{shownNow.map(screenLabel).join(" · ")}</span>,
          };
    });
    const toolsWithNotes: RequestPageStep[] = tools.map((tool) => ({
      ...tool,
      noteFailed: tool.failed,
      noteIcon: tool.note ? <Warning aria-hidden /> : undefined,
    }));
    return (
      <>
        <BackLink
          className="self-start px-3"
          onClick={() => setOpenRequest(undefined)}
        >
          Back
        </BackLink>
        <RequestPage
          head={
            <>
              <PageHead
                path={["Requests", time]}
                title={`${who}, ${time}`}
                sentence={deviceName(opened.device)}
              />
              {opened.words ? (
                <div className="flex flex-col gap-1 [overflow-wrap:anywhere]">
                  <p className="type-body-strong m-0">
                    “{opened.words.asked_text}”
                  </p>
                  <p className="type-body m-0 text-text-2">
                    {opened.words.answer_text || "No answer."}
                  </p>
                </div>
              ) : null}
            </>
          }
          facts={[
            { label: "Total", value: secondsLabel(total), mono: true },
            { label: "Person", value: who },
            { label: "Device", value: deviceName(opened.device) },
            ...(opened.was_typed ? [{ label: "Asked", value: "Typed" }] : []),
          ]}
          // By when they began: a tool stands under the step it ran in.
          steps={[...stepsWithCards, ...toolsWithNotes].sort(
            (one, other) => one.start - other.start,
          )}
          total={Math.max(total, 1)}
        />
      </>
    );
  }

  return (
    <>
      <PageHead title={TITLES[view]} sentence={SENTENCES[view]} />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      {undoProblem ? <Banner kind="error">{undoProblem}</Banner> : null}
      {chips}
      {body}
      {shown?.olderEntriesExist ? (
        <div
          ref={setSentinel}
          data-testid="logs-end"
          className="flex min-h-px justify-center"
        >
          {loadingMore ? <EmptyLine>Loading older entries…</EmptyLine> : null}
        </div>
      ) : null}
    </>
  );
}
