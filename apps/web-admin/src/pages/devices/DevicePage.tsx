import { Trash } from "@heem/assets/icons";
import {
  Banner,
  Button,
  Chip,
  DangerSection,
  Field,
  Icon,
  IconBox,
  PageHead,
  Segmented,
  Select,
  Setting,
  SettingsField,
  SettingsGrid,
  SettingsGroup,
  SettingsLine,
  Toggle,
} from "@heem/ui";
import { Fragment, useEffect, useRef, useState } from "react";
import { PageSaveBar } from "../../frame/PageSaveBar";
import {
  FoldedSettings,
  InterruptionNumbers,
  TurnEndChoice,
} from "../../turnTaking/TurnTakingFields";
import {
  INTERRUPTION_KEY,
  type InterruptionTexts,
  interruptionFits,
  interruptionTexts,
  interruptionToWire,
  withInterruptionEdits,
} from "../../turnTaking/turnTaking";
import { keptTyped, unsavedFields } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import type { DeviceRecord, DevicesApi } from "./api";
import { kindIcon, kindLabel } from "./DevicesList";
import {
  changedWithFollowing,
  type Following,
  groupsOf,
  isSameState,
  keysOf,
  type SettingLine,
  type SettingState,
  type SettingsState,
  stateOf,
  stateWithHousehold,
  wireKey,
} from "./deviceSettings";
import {
  EMPTY_PLACE,
  type PinnableList,
  PinnedAreasPicker,
} from "./PinnedAreasPicker";
import { problemLine } from "./SheetOverlay";

/** Before a device's id: the name of its unsaved changes, kept for the tab. */
export const DEVICE_FORMS = "panel/devices/";

/** What the page keeps: the typed name and room, and the settings. */
type Draft = {
  name: string;
  roomName: string;
  settings: SettingsState;
  /** Per line that can follow the household: whether the device has no value of its own. */
  following: Following;
};

/** Everything loaded for the page. */
type Loaded = {
  record: DeviceRecord;
  roomNames: string[];
  signedInAs: string;
  saved: Draft;
  /** The household's value of each line that can follow it. */
  household: SettingsState;
  /** The household's lists, which can be pinned; undefined when they could not be read. */
  lists: PinnableList[] | undefined;
};

/** What of a draft is not saved, setting by setting. */
type Unsaved = {
  name?: string;
  roomName?: string;
  settings?: Partial<SettingsState>;
  following?: Partial<Following>;
  /** Only the edited interruption numbers, so the others stay the server's. */
  interruption?: Partial<InterruptionTexts>;
};

/** The interruption numbers of a state: every kind of device has them. */
const numbersOf = (settings: SettingsState) =>
  settings[INTERRUPTION_KEY] as InterruptionTexts;

/** What is typed and not saved; undefined when nothing is. */
function unsavedOf(saved: Draft, draft: Draft): Unsaved | undefined {
  const fields = unsavedFields(saved, draft);
  if (!fields) return undefined;
  const { [INTERRUPTION_KEY]: _, ...settings } =
    unsavedFields(saved.settings, draft.settings) ?? {};
  return {
    ...fields,
    settings,
    following: unsavedFields(saved.following, draft.following),
    interruption: unsavedFields(
      numbersOf(saved.settings),
      numbersOf(draft.settings),
    ),
  };
}

/** The saved values with the kept ones over them, of the lines the page has. */
function draftWith(saved: Draft, kept: Unsaved | undefined): Draft {
  const known = <T extends object>(base: T, over?: Partial<T>): T => ({
    ...base,
    ...Object.fromEntries(
      Object.entries(over ?? {}).filter(([key]) => key in base),
    ),
  });
  return {
    name: kept?.name ?? saved.name,
    roomName: kept?.roomName ?? saved.roomName,
    settings: {
      ...known<SettingsState>(saved.settings, kept?.settings),
      [INTERRUPTION_KEY]: {
        ...numbersOf(saved.settings),
        ...kept?.interruption,
      },
    },
    following: known<Following>(saved.following, kept?.following),
  };
}

const ROOM_LIST_ID = "device-room-names";

/** Every half hour of the day as HH:MM, and the saved time when it is not one of them. */
function timeOptions(current: string): { value: string; label: string }[] {
  const times = Array.from({ length: 48 }, (_, half) => {
    const hour = String(Math.floor(half / 2)).padStart(2, "0");
    return `${hour}:${half % 2 === 0 ? "00" : "30"}`;
  });
  if (!times.includes(current)) times.push(current);
  return times.sort().map((time) => ({ value: time, label: time }));
}

/** Whether a personal device belongs to the viewer: a member sees only their own. */
function isOwn(owner?: string, viewer?: string, member?: boolean): boolean {
  return member === true || (owner !== undefined && owner === viewer);
}

/**
 * One device: its name and room, its settings by kind, and removing it. The
 * changes are saved together with the Save bar: only what changed is sent.
 */
export function DevicePage(props: {
  api: DevicesApi;
  device: string;
  /** The name or room was saved: the caller reloads its list. */
  onChanged: () => void;
  /** The device was removed: the caller reloads and leaves the page. */
  onRemoved: () => void;
  /** Whether the refreshed devices list says the device is online; the loaded record's value is used until it is known. */
  connected?: boolean;
  /**
   * A member's own device: its settings are read and saved as for an admin,
   * but the household's values and the owner's email are left out; the
   * server refuses them to a member.
   */
  member?: boolean;
  /** The person who looks at the page. Some settings of a device are its owner's alone. */
  viewer?: string;
}) {
  const { api, device, onChanged, onRemoved, connected, member, viewer } =
    props;
  const [loaded, setLoaded] = useState<Loaded>();
  const [draft, setDraft] = useState<Draft>();
  const [saving, setSaving] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [problem, setProblem] = useState("");
  // The keys the server did not take at the last save.
  const [refused, setRefused] = useState<readonly string[]>([]);
  // The interruption numbers are folded at first; one that does not fit opens them.
  const [numbersOpen, setNumbersOpen] = useState(false);
  const [showNumberProblems, setShowNumberProblems] = useState(false);
  // What was typed before the browser loaded the page again.
  const [kept] = useState(() => keptTyped<Unsaved>(DEVICE_FORMS + device));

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
    setLoaded(undefined);
    setDraft(undefined);
    setProblem("");
    (async () => {
      const record = await api.getDevice(device);
      const groups = groupsOf(
        record.device.kind,
        record.device.form,
        isOwn(record.device.person, viewer, member),
      );
      const followingKeys = groups
        .flatMap((group) => group.lines)
        .filter((line) => line.followsHousehold)
        .map((line) => line.key);
      const [rooms, values, householdValues, signedInAs, lists] =
        await Promise.all([
          member ? api.listRooms().catch(() => []) : api.listRooms(),
          api.readSettings(device, keysOf(groups)),
          followingKeys.length > 0 && !member
            ? api.readHouseholdSettings(followingKeys)
            : Promise.resolve([]),
          member
            ? Promise.resolve("You")
            : record.device.person
              ? api
                  .personName(record.device.person)
                  .catch(() => record.device.person as string)
              : Promise.resolve("Household"),
          // Without the lists the areas can still be picked.
          record.device.kind === "household"
            ? api.listPinnableLists().catch(() => undefined)
            : Promise.resolve([]),
        ]);
      const shown = stateWithHousehold(groups, values, householdValues);
      const saved: Draft = {
        name: record.device.name,
        roomName: record.device.room_name ?? "",
        settings: shown.settings,
        following: shown.following,
      };
      return {
        record,
        roomNames: rooms.map((room) => room.room_name),
        signedInAs,
        saved,
        household: shown.household,
        lists,
      };
    })().then(
      (found) => {
        if (!current) return;
        setLoaded(found);
        setDraft(draftWith(found.saved, kept));
      },
      (error: unknown) => current && setProblem(problemLine(error)),
    );
    return () => {
      current = false;
    };
  }, [api, device, member, viewer, kept]);

  // Until the page is loaded, what was kept stays kept.
  useKeptWhileOpen(
    DEVICE_FORMS + device,
    loaded && draft ? unsavedOf(loaded.saved, draft) : kept,
  );

  if (!loaded || !draft) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }
  const { record, saved, household: householdValues } = loaded;
  const { kind, form } = record.device;
  const groups = groupsOf(
    kind,
    form,
    isOwn(record.device.person, viewer, member),
  );
  const settingChanges = changedWithFollowing(saved, draft);
  const nameChanged = draft.name.trim() !== saved.name;
  const roomChanged = draft.roomName.trim() !== saved.roomName;
  const changeCount =
    settingChanges.length + (nameChanged ? 1 : 0) + (roomChanged ? 1 : 0);

  /** The interruption numbers that hold on the device now: its own, else the household's. */
  const numbersNow = async (shown: InterruptionTexts) => {
    const [own] = await api.readSettings(device, [INTERRUPTION_KEY]);
    if (own) return interruptionTexts(own.value);
    // A member may not read the household's.
    if (member) return shown;
    const [found] = await api.readHouseholdSettings([INTERRUPTION_KEY]);
    return interruptionTexts(found?.value);
  };

  const save = async () => {
    const four = draft.settings.pinned_areas;
    if (Array.isArray(four) && four.includes(EMPTY_PLACE)) {
      setProblem("Pick four areas for the bar first.");
      return;
    }
    // The interruption numbers, when they are sent: not when they follow the household.
    const numbers = settingChanges.some(
      (one) => one.setting_key === INTERRUPTION_KEY && one.value !== null,
    )
      ? numbersOf(draft.settings)
      : undefined;
    if (numbers && !interruptionFits(numbers)) {
      setNumbersOpen(true);
      setShowNumberProblems(true);
      setProblem("One of the numbers for talking over an answer does not fit.");
      return;
    }
    setShowNumberProblems(false);
    setRefused([]);
    setSaving(true);
    setProblem("");
    // What was written so far becomes the saved state, also when a later call fails.
    let next: Draft = {
      ...saved,
      settings: { ...saved.settings },
      following: { ...saved.following },
    };
    let household = householdValues;
    const keep = () => setLoaded({ ...loaded, saved: next, household });
    let listChanged = false;
    try {
      if (nameChanged) {
        await api.rename(device, draft.name.trim());
        next = { ...next, name: draft.name.trim() };
        listChanged = true;
      }
      if (roomChanged) {
        await api.setRoom(device, draft.roomName);
        next = { ...next, roomName: draft.roomName.trim() };
        listChanged = true;
      }
      if (settingChanges.length > 0) {
        let sent = draft.settings;
        let changes = settingChanges;
        if (numbers) {
          // The three are one value: the ones not edited here stay what holds now.
          const shownBefore = numbersOf(saved.settings);
          const merged = withInterruptionEdits(
            shownBefore,
            numbers,
            await numbersNow(shownBefore),
          );
          sent = { ...sent, [INTERRUPTION_KEY]: merged };
          changes = changes.map((one) =>
            one.setting_key === INTERRUPTION_KEY
              ? { ...one, value: interruptionToWire(merged) }
              : one,
          );
        }
        const denied = await api.writeSettings(device, changes);
        if (!mounted.current) return;
        setRefused(denied);
        if (denied.includes(INTERRUPTION_KEY)) setNumbersOpen(true);
        // A line that follows the household again shows what the household has now.
        const cleared = changes
          .filter((one) => one.value === null)
          .map((one) => one.setting_key)
          .filter((key) => !denied.includes(key));
        if (cleared.length > 0 && !member) {
          // When it cannot be read, the values from before stay shown.
          const values = await api
            .readHouseholdSettings(cleared)
            .catch(() => undefined);
          if (!mounted.current) return;
          if (values) {
            const found = stateOf(groups, values);
            const news = Object.fromEntries(
              cleared.map((key) => [key, found[key]]),
            );
            household = { ...household, ...news };
            sent = { ...sent, ...news };
          }
        }
        // What was edited while the save ran stays.
        setDraft(
          (shown) =>
            shown && {
              ...shown,
              settings: Object.fromEntries(
                Object.entries(shown.settings).map(([key, value]) => [
                  key,
                  value === draft.settings[key] &&
                  !denied.includes(wireKey(key))
                    ? sent[key]
                    : value,
                ]),
              ),
            },
        );
        for (const key of Object.keys(draft.settings)) {
          if (!denied.includes(wireKey(key))) {
            next.settings[key] = sent[key];
            if (key in draft.following)
              next.following[key] = draft.following[key];
          }
        }
        if (denied.length > 0) {
          const titles = groups
            .flatMap((group) => group.lines)
            .filter((line) => denied.includes(wireKey(line.key)))
            .map((line) => line.title);
          setProblem(`The server did not save: ${titles.join(", ")}.`);
        }
      }
    } catch (error) {
      if (mounted.current) setProblem(problemLine(error));
    }
    if (!mounted.current) return;
    if (listChanged) onChanged();
    keep();
    setSaving(false);
  };

  const remove = () => {
    setRemoving(true);
    setProblem("");
    api.revoke(device).then(
      () => {
        if (!mounted.current) return;
        setRemoving(false);
        onRemoved();
      },
      (error: unknown) => {
        if (!mounted.current) return;
        setRemoving(false);
        setProblem(problemLine(error));
      },
    );
  };

  const setSetting = (key: string, value: SettingState) =>
    setDraft({
      ...draft,
      settings: { ...draft.settings, [key]: value },
      following:
        key in draft.following
          ? { ...draft.following, [key]: false }
          : draft.following,
    });

  /** Back to following the household: the line shows the household's value again. */
  const followHousehold = (key: string) =>
    setDraft({
      ...draft,
      // A member cannot read the household's value: back to the line's start value.
      settings: {
        ...draft.settings,
        [key]: member ? saved.settings[key] : householdValues[key],
      },
      following: { ...draft.following, [key]: true },
    });

  const notSaved = (key: string) =>
    refused.includes(key) ? "The server did not save this." : undefined;

  const renderLine = (line: SettingLine) => {
    if (line.control !== "interruption_numbers") return renderOpenLine(line);
    const follows = draft.following[line.key];
    return (
      <FoldedSettings
        key={line.key}
        title={line.title}
        description={
          follows
            ? "Advanced. Follows the household."
            : "Advanced. This device has its own numbers."
        }
        changed={
          follows !== saved.following[line.key] ||
          !isSameState(saved.settings[line.key], draft.settings[line.key])
        }
        open={numbersOpen}
        onOpenChange={setNumbersOpen}
      >
        {renderOpenLine(line)}
      </FoldedSettings>
    );
  };

  const renderOpenLine = (line: SettingLine) => {
    // A member may not read the household's value, so a following line shows
    // no value, only that it follows (no invented number).
    if (member && line.followsHousehold && draft.following[line.key]) {
      return (
        <SettingsLine key={line.key}>
          <span className="type-label text-text-2">
            {line.title}: follows the household.
          </span>
          <Button
            kind="quiet"
            size="small"
            onClick={() =>
              setDraft({
                ...draft,
                following: { ...draft.following, [line.key]: false },
              })
            }
          >
            Set my own value
          </Button>
        </SettingsLine>
      );
    }
    const control = renderControl(line);
    if (!control || !line.followsHousehold) return control;
    const following = draft.following[line.key];
    return (
      <Fragment key={line.key}>
        {control}
        <SettingsLine>
          {following ? (
            <span className="type-label text-text-2">
              Follows the household.
            </span>
          ) : (
            <Button
              kind="quiet"
              size="small"
              onClick={() => followHousehold(line.key)}
            >
              Follow the household
            </Button>
          )}
        </SettingsLine>
      </Fragment>
    );
  };

  const renderControl = (line: SettingLine) => {
    const value = draft.settings[line.key];
    const changed = !isSameState(saved.settings[line.key], value);
    if (
      line.onlyWhen &&
      draft.settings[line.onlyWhen.key] !== line.onlyWhen.value
    ) {
      return null;
    }
    if (line.control === "pinned_areas") {
      return (
        <SettingsLine key={line.key}>
          <PinnedAreasPicker
            title={line.title}
            changed={changed}
            keys={value as string[]}
            lists={loaded.lists}
            onKeysChange={(keys) => {
              setProblem("");
              setSetting(line.key, keys);
            }}
          />
        </SettingsLine>
      );
    }
    if (line.control === "turn_end") {
      return (
        <TurnEndChoice
          key={line.key}
          value={value as number}
          changed={changed}
          message={notSaved(line.key)}
          onValueChange={(ms) => setSetting(line.key, ms)}
        />
      );
    }
    if (line.control === "interruption_numbers") {
      return (
        <InterruptionNumbers
          key={line.key}
          texts={value as InterruptionTexts}
          saved={saved.settings[line.key] as InterruptionTexts}
          showProblems={showNumberProblems}
          message={notSaved(line.key)}
          onChange={(texts) => setSetting(line.key, texts)}
        />
      );
    }
    if (line.control === "time") {
      return (
        <SettingsLine key={line.key}>
          <Select
            label={line.title}
            changed={changed}
            options={timeOptions(value as string)}
            value={value as string}
            onValueChange={(next) => setSetting(line.key, next)}
          />
        </SettingsLine>
      );
    }
    if (line.control === "switch") {
      return (
        <Setting
          key={line.key}
          title={line.title}
          description={line.description}
          changed={changed}
        >
          <Toggle
            aria-label={line.title}
            checked={value as boolean}
            onCheckedChange={(on) => setSetting(line.key, on)}
          />
        </Setting>
      );
    }
    if (line.control === "select") {
      return (
        <SettingsLine key={line.key}>
          <Select
            label={line.title}
            changed={changed}
            options={line.options ?? []}
            value={value as string}
            onValueChange={(next) => setSetting(line.key, next)}
          />
        </SettingsLine>
      );
    }
    if (line.control === "seconds") {
      const { min, max } = line.secondsRange ?? { min: 0, max: undefined };
      return (
        <SettingsLine key={line.key}>
          <Field
            label={line.title}
            changed={changed}
            type="number"
            unit="seconds"
            min={min}
            max={max}
            value={String(value)}
            onValueChange={(typed) => {
              const seconds = Math.floor(Number(typed));
              if (typed === "" || seconds < min) return;
              setSetting(line.key, Math.min(seconds, max ?? seconds));
            }}
          />
        </SettingsLine>
      );
    }
    return (
      <SettingsLine key={line.key}>
        <SettingsField label={line.title} changed={changed}>
          <Segmented
            aria-label={line.title}
            options={line.options ?? []}
            value={value as string}
            onValueChange={(next) => setSetting(line.key, next)}
          />
        </SettingsField>
        {line.description ? (
          <span className="type-label text-text-2">{line.description}</span>
        ) : null}
      </SettingsLine>
    );
  };

  const online = connected ?? record.device.connected;
  return (
    <>
      <PageHead
        path={["Devices", saved.name]}
        title={saved.name}
        sentence={`${kindLabel(kind, form)} · ${online ? "Online" : "Offline"}`}
        leading={
          <IconBox large>
            <Icon icon={kindIcon(kind, form)} />
          </IconBox>
        }
        status={
          <Chip kind={online ? "success" : "label"} dot>
            {online ? "Online" : "Offline"}
          </Chip>
        }
      />
      <SettingsGroup heading="This device">
        <SettingsGrid>
          <Field
            label="Name"
            changed={nameChanged}
            value={draft.name}
            onValueChange={(name) => setDraft({ ...draft, name })}
          />
          <Field
            label="Room"
            changed={roomChanged}
            list={ROOM_LIST_ID}
            value={draft.roomName}
            onValueChange={(roomName) => setDraft({ ...draft, roomName })}
          />
          <Field label="Kind" readOnly value={kindLabel(kind, form)} />
          {member ? null : (
            <Field label="Signed in as" readOnly value={loaded.signedInAs} />
          )}
        </SettingsGrid>
        <datalist id={ROOM_LIST_ID}>
          {loaded.roomNames.map((roomName) => (
            <option key={roomName} value={roomName} />
          ))}
        </datalist>
      </SettingsGroup>
      {groups.map((group) => (
        <SettingsGroup
          key={group.heading}
          heading={group.heading}
          sentence={group.sentence}
        >
          {group.lines.map(renderLine)}
        </SettingsGroup>
      ))}
      {/* Provisional: DangerSection asks by a typed word, so no extra "Remove <name>?" sheet. */}
      <DangerSection
        heading="Dangerous actions"
        actions={[
          {
            id: "remove",
            icon: <Icon icon={Trash} />,
            title: "Remove this device",
            summary: "Takes it out of the household.",
            consequence: `${saved.name} is signed out and taken out of the household.`,
            word: "Remove",
            status: removing ? "working" : undefined,
          },
        ]}
        onConfirm={remove}
      />
      <PageSaveBar
        problem={problem}
        changeCount={changeCount}
        saving={saving}
        onDiscard={() => {
          setDraft(saved);
          setProblem("");
          setRefused([]);
          setShowNumberProblems(false);
        }}
        onSave={save}
      />
    </>
  );
}
