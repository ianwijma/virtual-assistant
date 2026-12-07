import {
  Devices,
  Ear,
  ListMagnifyingGlass,
  Microphone,
  PuzzlePiece,
  Receipt,
  ShieldCheck,
  Users,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { Label } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import {
  type AuditDay,
  AuditEmpty,
  AuditEntry,
  type AuditEntryProps,
  type AuditFilter,
  AuditFilters,
  AuditLog,
  AuditNoMatch,
  type AuditPerson,
} from "./AuditLog";
import { clearedFilters } from "./audit-log";

const meta: Meta<typeof AuditLog> = {
  title: "Tools/Audit Log",
  component: AuditLog,
};
export default meta;
type Story = StoryObj<typeof AuditLog>;

const alex: AuditPerson = {
  name: "Alex",
  initial: "A",
  accentClass: "accent-tide",
};
const sam: AuditPerson = {
  name: "Sam",
  initial: "S",
  accentClass: "accent-ember",
};

type Entry = Omit<AuditEntryProps, "narrow">;

const wakeWord: Entry = {
  person: alex,
  what: "Wake word of Kitchen tablet",
  from: "Hey Juno",
  to: "Hey Kitchen",
  when: "Alex · 09:20",
};
const samAccent: Entry = {
  person: sam,
  what: "Accent of Sam",
  from: "Tide",
  to: "Ember",
  when: "Sam · 20:41",
};
const bedroom: Entry = {
  person: alex,
  what: "Bedroom tablet",
  from: "Waiting",
  to: "Approved",
  when: "Alex · 18:01",
  reason: "The tablet has already signed in.",
};
const kit: Entry = {
  person: alex,
  what: "Kit",
  from: "Member",
  to: "Removed",
  when: "Alex · 07:30",
  reason: "Their data was removed with them.",
};
const invite: Entry = {
  person: alex,
  what: "Invite to Mia",
  from: "Not sent",
  to: "Sent",
  when: "Alex · 20:02",
  reason: "The invite has been sent. It cannot be taken back.",
};
const undid: Entry = {
  person: alex,
  what: "Alex undid: Wake word of Kitchen tablet",
  from: "Hey Kitchen",
  to: "Hey Juno",
  when: "Alex · 09:31",
  kind: "undo",
  reason: "An undo. Change it again to redo.",
};
const undoneWake: Entry = { ...wakeWord, kind: "undone" };
const undoJo: Entry = {
  person: alex,
  what: "Alex undid: Role of Jo",
  from: "Member",
  to: "Admin",
  when: "Alex · 10:02",
  kind: "undo",
  reason: "An undo. Change it again to redo.",
};

const noop = () => {};

// The entries in a plain box, as the page has them.
function Entries({ entries, narrow }: { entries: Entry[]; narrow?: boolean }) {
  return (
    <Surface className="w-full p-1">
      <List kind="inset" className="p-[0]">
        {entries.map((entry) => (
          <AuditEntry
            key={entry.what + entry.when}
            onOpen={noop}
            narrow={narrow}
            {...entry}
          />
        ))}
      </List>
    </Surface>
  );
}

function One({ caption, entries }: { caption: string; entries: Entry[] }) {
  return (
    <Cell caption={caption} width={640}>
      <Entries entries={entries} />
    </Cell>
  );
}

export const KindsOfEntry: Story = {
  name: "Kinds of entry",
  render: () => (
    <OnBackdrop align="top">
      <One caption="Can be undone" entries={[wakeWord, samAccent]} />
    </OnBackdrop>
  ),
};

export const AChangeThatCannotBeUndone: Story = {
  name: "A change that cannot be undone",
  render: () => (
    <OnBackdrop align="top">
      <One
        caption="A reason in place of Undo"
        entries={[bedroom, kit, invite]}
      />
    </OnBackdrop>
  ),
};

export const UndoWaitingAndUndone: Story = {
  name: "Undo waiting, and undone",
  render: () => (
    <OnBackdrop align="top">
      <One
        caption="Undo pressed, waiting"
        entries={[{ ...wakeWord, undoing: true }]}
      />
      <One
        caption="Undone: the new entry above, the original dimmed under it"
        entries={[undid, undoneWake]}
      />
    </OnBackdrop>
  ),
};

export const HoverPressedAndFocus: Story = {
  name: "Hover, pressed and focus",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="active"]'],
      // The ring belongs to the row's own button.
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
  render: () => (
    <OnBackdrop align="top">
      <One
        caption="Hover"
        entries={[{ ...wakeWord, "data-state": "hover" } as Entry]}
      />
      <One
        caption="Pressed"
        entries={[{ ...wakeWord, "data-state": "active" } as Entry]}
      />
      <One
        caption="Focus"
        entries={[{ ...wakeWord, "data-state": "focus" } as Entry]}
      />
    </OnBackdrop>
  ),
};

const noneSet: AuditFilter[] = [
  { name: "Person" },
  { name: "Kind of thing" },
  { name: "Any time" },
];
const twoSet: AuditFilter[] = [
  { name: "Person", value: "Alex" },
  { name: "Kind of thing", value: "Devices" },
  { name: "Any time" },
];

export const FilterChips: Story = {
  name: "Filter chips",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="None set" width={640}>
        <AuditFilters filters={noneSet} />
      </Cell>
      <Cell caption="Two set" width={640}>
        <AuditFilters filters={twoSet} />
      </Cell>
    </OnBackdrop>
  ),
};

export const EmptyAndNothingMatches: Story = {
  name: "Empty, and nothing matches",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Empty" width={500}>
        <AuditEmpty />
      </Cell>
      <Cell caption="Nothing matches" width={500}>
        <AuditNoMatch />
      </Cell>
    </OnBackdrop>
  ),
};

const today: AuditDay = {
  label: "Today",
  entries: [
    { id: "wake", ...wakeWord },
    {
      id: "email",
      person: alex,
      what: "Email ability of Juno",
      from: "Off",
      to: "On",
      when: "Alex · 09:12",
    },
    { id: "undo-jo", ...undoJo },
  ],
};
const yesterday: AuditDay = {
  label: "Yesterday",
  entries: [
    { id: "sam", ...samAccent },
    {
      id: "glass",
      person: alex,
      what: "Glass level of Kitchen tablet",
      from: "Clear",
      to: "Thicker",
      when: "Alex · 18:03",
    },
    { id: "bedroom", ...bedroom },
  ],
};
const monday: AuditDay = {
  label: "Monday 30 November",
  entries: [
    { id: "kit", ...kit },
    {
      id: "role",
      person: alex,
      what: "Role of Jo",
      from: "Admin",
      to: "Member",
      when: "Alex · 21:10",
    },
  ],
};

// Stand-in for the admin side bar, which is another thread's part.
function SideBar({ selected }: { selected: string }) {
  const groups: { label: string; items: [string, typeof Users][] }[] = [
    {
      label: "Household",
      items: [
        ["People", Users],
        ["Devices", Devices],
      ],
    },
    {
      label: "System",
      items: [
        ["Modules", PuzzlePiece],
        ["Speech", Microphone],
      ],
    },
    {
      label: "Logs",
      items: [
        ["Summoning", Ear],
        ["Requests", ListMagnifyingGlass],
        ["Admin access", ShieldCheck],
        ["Audit", Receipt],
      ],
    },
  ];
  return (
    <Glass className="flex w-[240px] flex-none flex-col gap-2 p-2">
      {groups.map((group) => (
        <div key={group.label}>
          <Label>{group.label}</Label>
          <List kind="inset" className="p-[0]">
            {group.items.map(([name, glyph]) => (
              <Row
                key={name}
                onClick={noop}
                selected={name === selected}
                leading={<Icon icon={glyph} />}
                title={name}
              />
            ))}
          </List>
        </div>
      ))}
    </Glass>
  );
}

// Stand-in for the page head, which is another thread's part.
function PageHead({ narrow }: { narrow?: boolean }) {
  return (
    <div className="flex items-center gap-3 pb-[0]">
      {narrow ? null : (
        <IconBox large>
          <Icon icon={Receipt} />
        </IconBox>
      )}
      <div className="flex flex-col">
        {narrow ? null : <h2 className="type-title m-[0]">Audit</h2>}
        <p className="type-label m-[0] text-text-2">
          Every change of a setting, newest first.
        </p>
      </div>
    </div>
  );
}

function Slice({
  width,
  height,
  className,
  children,
}: {
  width: number;
  height: number;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={`relative flex max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid bg-bg ${className ?? ""}`}
      style={{ width, height }}
    >
      {children}
    </div>
  );
}

function WidePage({
  filters,
  days,
  height,
}: {
  filters: AuditFilter[];
  days: AuditDay[];
  height: number;
}) {
  const [state, setState] = useState(filters);
  return (
    <Slice width={1000} height={height} className="gap-2 p-2">
      <SideBar selected="Audit" />
      <Surface className="flex min-w-[0] flex-1 flex-col gap-2 overflow-hidden p-4">
        <PageHead />
        <AuditLog
          filters={state}
          days={days}
          onClearFilters={() => setState(clearedFilters(state))}
        />
      </Surface>
    </Slice>
  );
}

export const InTheAdminPanelWide: Story = {
  name: "In the admin panel, wide",
  render: () => (
    <OnBackdrop align="top">
      <WidePage
        filters={noneSet}
        days={[today, yesterday, monday]}
        height={720}
      />
    </OnBackdrop>
  ),
};

export const InTheAdminPanelWideFiltered: Story = {
  name: "In the admin panel, wide, filtered",
  render: () => (
    <OnBackdrop align="top">
      <WidePage
        filters={twoSet}
        days={[
          {
            label: "Yesterday",
            entries: [yesterday.entries[1], yesterday.entries[0]],
          },
        ]}
        height={460}
      />
    </OnBackdrop>
  ),
};

export const ANarrowScreen: Story = {
  name: "A narrow screen",
  render: () => (
    <OnBackdrop align="top">
      <Slice width={320} height={760} className="flex-col gap-2 p-2">
        <Surface className="flex flex-1 flex-col gap-2 overflow-hidden p-3">
          <PageHead narrow />
          <AuditLog
            narrow
            filters={noneSet}
            days={[
              {
                label: "Today",
                entries: [
                  { id: "wake", ...wakeWord },
                  { id: "bedroom", ...bedroom },
                ],
              },
              { label: "Yesterday", entries: [{ id: "sam", ...samAccent }] },
            ]}
          />
        </Surface>
      </Slice>
    </OnBackdrop>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Roomy" width={640}>
        <div className="roomy w-full">
          <Entries entries={[wakeWord, bedroom]} />
        </div>
      </Cell>
      <Cell caption="Compact" width={640}>
        <div className="compact w-full">
          <Entries entries={[wakeWord, bedroom]} />
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

export const CanAnUndoBeUndone: Story = {
  name: "Can an undo be undone?",
  render: () => (
    <OnBackdrop align="top">
      <One caption="An undo entry" entries={[undoJo]} />
    </OnBackdrop>
  ),
};

export const ATableForLogs: Story = {
  name: "A table for logs",
  render: () => (
    <OnBackdrop align="top">
      <One caption="An audit entry is a row" entries={[samAccent]} />
    </OnBackdrop>
  ),
};
