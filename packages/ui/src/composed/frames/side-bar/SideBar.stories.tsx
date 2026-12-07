import {
  Devices,
  Images,
  Microphone,
  Palette,
  Sparkle,
  Users,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Count } from "../../../core/badge/Badge";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { Label } from "../../../core/label/Label";
import { List, Row, RowChevron } from "../../../core/row/Row";
import { Cell, FocusOnMount } from "../../../core/story/stories";
import { Surface } from "../../../core/surface/Surface";
import { ListColumn } from "../list-column/ListColumn";
import { deviceGroups } from "../list-column/samples";
import { Viewport } from "../story/Viewport";
import { stillStates } from "../story/stillStates";
import { SideBar, type SideBarGroup, type SideBarProps } from "./SideBar";
import {
  adminGroups,
  adminPerson,
  appGroups,
  appPerson,
  DevicePage,
  Frame,
  Opts,
  PageColumn,
  type Patch,
  Section,
  Slice,
  Stage,
} from "./samples";

const meta: Meta<typeof SideBar> = {
  title: "Composed/Side bar",
  component: SideBar,
  decorators: [stillStates],
  // Pointer and key states as stills, marked with data-state.
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="pressed"]'],
      focusVisible: [
        '[data-state="focus"] > button',
        'button[data-state="focus"]',
      ],
    },
  },
};
export default meta;
type Story = StoryObj<typeof SideBar>;

const choose = () => {};

type BarProps = Partial<SideBarProps> & { height?: number; patch?: Patch };

function AdminBar({ height = 470, patch, ...rest }: BarProps) {
  return (
    <Frame height={height}>
      <SideBar
        groups={adminGroups(patch)}
        selectedId="devices"
        searchPlaceholder="Search settings"
        person={adminPerson}
        onSelect={choose}
        {...rest}
      />
    </Frame>
  );
}

function AppBar({ height = 640, patch, ...rest }: BarProps) {
  return (
    <Frame height={height}>
      <SideBar
        groups={appGroups(patch)}
        selectedId="overview"
        searchPlaceholder="Search areas"
        person={appPerson}
        onSelect={choose}
        {...rest}
      />
    </Frame>
  );
}

function AdminDestinations() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Devices is chosen">
          <AdminBar />
        </Cell>
        <Cell caption="People is chosen">
          <AdminBar selectedId="people" />
        </Cell>
      </Opts>
    </Stage>
  );
}

function SmallPoints() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Accent word">
          <AdminBar height={540} />
        </Cell>
      </Opts>
    </Stage>
  );
}

// The pencil changes the four: Done, numbered slots, a chosen slot, and a
// touch on an area under All areas puts it there.
function ChangeThePinned() {
  const base = appGroups();
  const everyEntry = base.flatMap((group) => group.entries);
  const [pinnedIds, setPinnedIds] = useState(
    base[0]?.entries.map((entry) => entry.id) ?? [],
  );
  const [editing, setEditing] = useState(false);
  const [chosenSlot, setChosenSlot] = useState<number>();
  const entryOf = (id: string) => everyEntry.find((entry) => entry.id === id);
  const pinned = pinnedIds.flatMap((id) => entryOf(id) ?? []);
  const groups = [
    {
      ...(base[0] as SideBarGroup),
      entries: pinned,
      editing,
      chosenSlot,
      onEdit: () => setEditing(true),
      onDone: () => {
        setEditing(false);
        setChosenSlot(undefined);
      },
      onChooseSlot: setChosenSlot,
    },
    {
      ...(base[1] as SideBarGroup),
      entries: everyEntry.filter((entry) => !pinnedIds.includes(entry.id)),
    },
  ];
  const pick = (id: string) => {
    if (editing && chosenSlot !== undefined) {
      setPinnedIds(
        pinnedIds.map((was, at) => (at === chosenSlot - 1 ? id : was)),
      );
    }
  };
  return (
    <Frame height={640}>
      <SideBar
        groups={groups}
        selectedId="overview"
        searchPlaceholder="Search areas"
        person={appPerson}
        onSelect={pick}
      />
    </Frame>
  );
}

function AppAreas() {
  return (
    <Stage>
      <Opts>
        <Cell caption="The Overview is open">
          <ChangeThePinned />
        </Cell>
        <Cell caption="An area that is not one of the four is open">
          <AppBar selectedId="lists" />
        </Cell>
      </Opts>
    </Stage>
  );
}

function Typing() {
  const [typed, setTyped] = useState("wake");
  return (
    <FocusOnMount>
      <AdminBar height={540} searchValue={typed} onSearchChange={setTyped} />
    </FocusOnMount>
  );
}

function SearchTyped() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Typing in the admin panel">
          <Typing />
        </Cell>
        <Cell caption="At rest, for comparison">
          <AdminBar height={540} />
        </Cell>
      </Opts>
    </Stage>
  );
}

function WithACount() {
  return (
    <Stage>
      <Opts>
        <Cell caption="A device is waiting">
          <AdminBar height={540} patch={{ devices: { count: 1 } }} />
        </Cell>
        <Cell caption="Three on the Timeline">
          <AppBar patch={{ timeline: { count: 3 } }} />
        </Cell>
      </Opts>
    </Stage>
  );
}

function ARail() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Admin panel, hovering Assistants">
          <AdminBar
            rail
            height={540}
            patch={{
              devices: { count: 1 },
              assistants: { state: "hover" },
            }}
          />
        </Cell>
        <Cell caption="App, hovering Juno">
          <AppBar
            rail
            patch={{ timeline: { count: 3 }, juno: { state: "hover" } }}
          />
        </Cell>
      </Opts>
    </Stage>
  );
}

function ItemStates() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Devices chosen; Assistants hover, People pressed, Accents focus">
          <AdminBar
            height={540}
            patch={{
              assistants: { state: "hover" },
              people: { state: "pressed" },
              accents: { state: "focus" },
            }}
          />
        </Cell>
        <Cell caption="Chosen, hover; the person, hover">
          <AdminBar
            height={540}
            patch={{ devices: { state: "hover" } }}
            person={{ ...adminPerson, state: "hover" }}
          />
        </Cell>
        <Cell caption="The person, pressed">
          <AdminBar
            height={540}
            person={{ ...adminPerson, state: "pressed" }}
          />
        </Cell>
        <Cell caption="The person, focus">
          <AdminBar height={540} person={{ ...adminPerson, state: "focus" }} />
        </Cell>
      </Opts>
    </Stage>
  );
}

function GlassOrPlain() {
  return (
    <Stage>
      <Opts>
        <Cell caption="Glass">
          <AdminBar height={540} />
        </Cell>
        <Cell caption="Plain, on a surface">
          <AdminBar height={540} plain />
        </Cell>
      </Opts>
    </Stage>
  );
}

function PhoneRows({
  rows,
}: {
  rows: { id: string; title: string; icon: typeof Devices; count?: number }[];
}) {
  return (
    <Surface>
      <List>
        {rows.map((row) => (
          <Row
            key={row.id}
            onClick={choose}
            leading={
              <IconBox>
                <Icon icon={row.icon} small />
              </IconBox>
            }
            title={row.title}
            end={
              <>
                {row.count === undefined ? null : <Count value={row.count} />}
                <RowChevron />
              </>
            }
          />
        ))}
      </List>
    </Surface>
  );
}

function NarrowScreen() {
  return (
    <Stage>
      <Cell caption="Phone: the destinations as a list page">
        <Viewport width={320} height={520} className="flex flex-col">
          <div className="flex flex-col gap-2 p-3">
            <span className="type-title px-1">Settings</span>
            <div>
              <Label>Household</Label>
              <PhoneRows
                rows={[
                  { id: "devices", title: "Devices", icon: Devices, count: 1 },
                  { id: "assistants", title: "Assistants", icon: Sparkle },
                  { id: "people", title: "People", icon: Users },
                  { id: "accents", title: "Accents", icon: Palette },
                ]}
              />
            </div>
            <div>
              <Label>System</Label>
              <PhoneRows
                rows={[
                  { id: "speech", title: "Speech", icon: Microphone },
                  { id: "wallpapers", title: "Wallpapers", icon: Images },
                ]}
              />
            </div>
            <Surface>
              <List>
                <Row
                  onClick={choose}
                  leading={
                    <Avatar size={32} className="accent-tide">
                      A
                    </Avatar>
                  }
                  title="Alex"
                  description="Admin"
                  end={<RowChevron />}
                />
              </List>
            </Surface>
          </div>
        </Viewport>
      </Cell>
    </Stage>
  );
}

function RoomyAndCompactBars() {
  return (
    <div className="flex flex-col gap-3">
      <Stage>
        <Cell caption="Roomy">
          <AdminBar height={540} patch={{ devices: { count: 1 } }} />
        </Cell>
      </Stage>
      <div className="compact">
        <Stage>
          <Opts>
            <Cell caption="Compact">
              <AdminBar height={540} patch={{ devices: { count: 1 } }} />
            </Cell>
            <Cell caption="Compact, app">
              <AppBar height={560} patch={{ timeline: { count: 3 } }} />
            </Cell>
          </Opts>
        </Stage>
      </div>
    </div>
  );
}

function ThreeColumns({ width }: { width: number | string }) {
  return (
    <div className="compact">
      <Stage>
        <Slice width={width}>
          <SideBar
            groups={adminGroups()}
            selectedId="devices"
            searchPlaceholder="Search settings"
            person={adminPerson}
            onSelect={choose}
          />
          <ListColumn
            title="Devices"
            groups={deviceGroups()}
            selectedId="kitchen"
            addLabel="Add a device"
            onSelect={choose}
          />
          <DevicePage />
        </Slice>
      </Stage>
    </div>
  );
}

function TwoColumnsWithRail({ width }: { width: number }) {
  return (
    <div className="compact">
      <Stage>
        <Slice width={width}>
          <SideBar
            rail
            groups={adminGroups({ devices: { count: 1 } })}
            selectedId="devices"
            searchPlaceholder="Search settings"
            person={adminPerson}
            onSelect={choose}
          />
          <ListColumn
            title="Devices"
            groups={deviceGroups()}
            selectedId="kitchen"
            addLabel="Add a device"
            onSelect={choose}
          />
          <DevicePage />
        </Slice>
      </Stage>
    </div>
  );
}

export const WholePage: Story = {
  name: "Whole page",
  render: () => (
    <PageColumn>
      <Section title="Admin panel: the destinations">
        <AdminDestinations />
      </Section>
      <Section title="App: the areas, four of them pinned">
        <AppAreas />
      </Section>
      <Section title="With a search typed">
        <SearchTyped />
      </Section>
      <Section title="With a count">
        <WithACount />
      </Section>
      <Section title="A rail of icons">
        <ARail />
      </Section>
      <Section title="States of an item">
        <ItemStates />
      </Section>
      <Section title="On glass or plain">
        <GlassOrPlain />
      </Section>
      <Section title="On a narrow screen">
        <NarrowScreen />
      </Section>
      <Section title="Roomy and compact">
        <RoomyAndCompactBars />
      </Section>
      <Section title="In a three-column page">
        <ThreeColumns width="100%" />
      </Section>
      <Section title="In two columns with a rail">
        <TwoColumnsWithRail width={760} />
      </Section>
      <Section title="Small points">
        <SmallPoints />
      </Section>
    </PageColumn>
  ),
};

export const AdminPanelTheDestinations: Story = {
  name: "Admin panel: the destinations",
  render: () => <AdminDestinations />,
};

export const AppTheAreasFourOfThemPinned: Story = {
  name: "App: the areas, four of them pinned",
  render: () => <AppAreas />,
};

export const WithASearchTyped: Story = {
  name: "With a search typed",
  render: () => <SearchTyped />,
};

export const WithACountStory: Story = {
  name: "With a count",
  render: () => <WithACount />,
};

export const ARailOfIcons: Story = {
  name: "A rail of icons",
  render: () => <ARail />,
};

export const StatesOfAnItem: Story = {
  name: "States of an item",
  render: () => <ItemStates />,
};

export const OnGlassOrPlain: Story = {
  name: "On glass or plain",
  render: () => <GlassOrPlain />,
};

export const OnANarrowScreen: Story = {
  name: "On a narrow screen",
  render: () => <NarrowScreen />,
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => <RoomyAndCompactBars />,
};

export const InAThreeColumnPage: Story = {
  name: "In a three-column page",
  render: () => <ThreeColumns width={1000} />,
};

export const InTwoColumnsWithARail: Story = {
  name: "In two columns with a rail",
  render: () => <TwoColumnsWithRail width={760} />,
};

export const SmallPointsStory: Story = {
  name: "Small points",
  render: () => <SmallPoints />,
};
