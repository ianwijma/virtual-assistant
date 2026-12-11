import { Trash } from "@heem/assets/icons";
import {
  Banner,
  Chip,
  DangerSection,
  Field,
  Icon,
  IconBox,
  PageHead,
  SaveBar,
  Segmented,
  Select,
  Setting,
  SettingsField,
  SettingsGrid,
  SettingsGroup,
  SettingsLine,
  Toggle,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { DeviceRecord, DevicesApi } from "./api";
import { kindIcon, kindLabel } from "./DevicesList";
import {
  changedValues,
  groupsOf,
  keysOf,
  type SettingLine,
  type SettingsState,
  stateOf,
  wireKey,
} from "./deviceSettings";
import { problemLine } from "./SheetOverlay";

/** What the page keeps: the typed name and room, and the settings. */
type Draft = { name: string; roomName: string; settings: SettingsState };

/** Everything loaded for the page. */
type Loaded = {
  record: DeviceRecord;
  roomNames: string[];
  signedInAs: string;
  saved: Draft;
};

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
}) {
  const { api, device, onChanged, onRemoved, connected } = props;
  const [loaded, setLoaded] = useState<Loaded>();
  const [draft, setDraft] = useState<Draft>();
  const [saving, setSaving] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [problem, setProblem] = useState("");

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
      const groups = groupsOf(record.device.kind);
      const [rooms, values, signedInAs] = await Promise.all([
        api.listRooms(),
        api.readSettings(device, keysOf(groups)),
        record.device.person
          ? api
              .personEmail(record.device.person)
              .catch(() => record.device.person as string)
          : Promise.resolve("Household"),
      ]);
      const saved: Draft = {
        name: record.device.name,
        roomName: record.device.room_name ?? "",
        settings: stateOf(groups, values),
      };
      return {
        record,
        roomNames: rooms.map((room) => room.room_name),
        signedInAs,
        saved,
      };
    })().then(
      (found) => {
        if (!current) return;
        setLoaded(found);
        setDraft(found.saved);
      },
      (error: unknown) => current && setProblem(problemLine(error)),
    );
    return () => {
      current = false;
    };
  }, [api, device]);

  if (!loaded || !draft) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }
  const { record, saved } = loaded;
  const kind = record.device.kind;
  const groups = groupsOf(kind);
  const settingChanges = changedValues(saved.settings, draft.settings);
  const nameChanged = draft.name.trim() !== saved.name;
  const roomChanged = draft.roomName.trim() !== saved.roomName;
  const changeCount =
    settingChanges.length + (nameChanged ? 1 : 0) + (roomChanged ? 1 : 0);

  const save = async () => {
    setSaving(true);
    setProblem("");
    // What was written so far becomes the saved state, also when a later call fails.
    let next: Draft = { ...saved, settings: { ...saved.settings } };
    const keep = () => setLoaded({ ...loaded, saved: next });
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
        const denied = await api.writeSettings(device, settingChanges);
        for (const key of Object.keys(draft.settings)) {
          if (!denied.includes(wireKey(key))) {
            next.settings[key] = draft.settings[key];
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

  const setSetting = (key: string, value: string | boolean | number) =>
    setDraft({ ...draft, settings: { ...draft.settings, [key]: value } });

  const renderLine = (line: SettingLine) => {
    const value = draft.settings[line.key];
    const changed = saved.settings[line.key] !== value;
    if (
      line.onlyWhen &&
      draft.settings[line.onlyWhen.key] !== line.onlyWhen.value
    ) {
      return null;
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
      return (
        <SettingsLine key={line.key}>
          <Field
            label={line.title}
            changed={changed}
            type="number"
            unit="seconds"
            min={0}
            value={String(value)}
            onValueChange={(typed) => {
              const seconds = Math.floor(Number(typed));
              if (typed !== "" && seconds >= 0) setSetting(line.key, seconds);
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
        sentence={`${kindLabel(kind)} · ${online ? "Online" : "Offline"}`}
        leading={
          <IconBox large>
            <Icon icon={kindIcon(kind)} />
          </IconBox>
        }
        status={
          <Chip kind={online ? "success" : "label"} dot>
            {online ? "Online" : "Offline"}
          </Chip>
        }
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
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
          <Field label="Kind" readOnly value={kindLabel(kind)} />
          <Field label="Signed in as" readOnly value={loaded.signedInAs} />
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
      <SaveBar
        className="sticky bottom-0"
        changeCount={changeCount}
        saving={saving}
        onDiscard={() => {
          setDraft(saved);
          setProblem("");
        }}
        onSave={save}
      />
    </>
  );
}
