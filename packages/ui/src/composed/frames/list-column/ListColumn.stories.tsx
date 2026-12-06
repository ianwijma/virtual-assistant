import {
  Bell,
  DeviceMobile,
  DeviceTablet,
  Devices,
  Microphone,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { stillStates } from "../story/stillStates";
import { Avatar } from "../../../core/avatar/Avatar";
import { Count, Dot } from "../../../core/badge/Badge";
import { Chip } from "../../../core/chip/Chip";
import { Cell } from "../../../core/story/stories";
import { SideBar } from "../side-bar/SideBar";
import {
  adminGroups,
  adminPerson,
  DevicePage,
  Frame,
  Opts,
  PageColumn,
  QuietColumn,
  Section,
  Slice,
  Stage,
} from "../side-bar/samples";
import {
  ListColumn,
  type ListColumnGroup,
  type ListColumnItem,
  type ListColumnProps,
  ListResults,
} from "./ListColumn";
import { deviceGroups, devices, iconLead, waitingGroup } from "./samples";

const meta: Meta<typeof ListColumn> = {
  title: "Composed/List column",
  component: ListColumn,
  decorators: [stillStates],
  // Pointer and key states as stills, marked with data-state.
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"]'],
      active: ['[data-state="pressed"]'],
      focusVisible: ['[data-state="focus"] > button'],
    },
  },
};
export default meta;
type Story = StoryObj<typeof ListColumn>;

const choose = () => {};

function single(items: ListColumnItem[]): ListColumnGroup[] {
  return [{ id: "all", items }];
}

function Column({ height, ...rest }: ListColumnProps & { height?: number }) {
  const column = <ListColumn onSelect={choose} onAdd={choose} {...rest} />;
  return height ? <Frame height={height}>{column}</Frame> : column;
}

function KindsOfItem() {
  return (
    <Stage>
      <Opts>
        <Cell caption="No second line, no lead">
          <Column
            title="Title only"
            selectedId="display"
            groups={single([
              { id: "voice", title: "Voice" },
              { id: "wake", title: "Wake word" },
              { id: "display", title: "Display" },
            ])}
          />
        </Cell>
        <Cell caption="Icon box">
          <Column
            title="Icon and two lines"
            groups={single([
              {
                id: "kitchen",
                title: "Kitchen tablet",
                description: "Household tablet",
                lead: iconLead(DeviceTablet),
              },
              {
                id: "office",
                title: "Office desktop",
                description: "Desktop",
                lead: iconLead(Devices),
              },
            ])}
          />
        </Cell>
        <Cell caption="Avatar">
          <Column
            title="People"
            selectedId="alex"
            groups={single([
              {
                id: "alex",
                title: "Alex",
                description: "Admin",
                lead: (
                  <Avatar size={32} className="accent-tide">
                    A
                  </Avatar>
                ),
              },
              {
                id: "sam",
                title: "Sam",
                description: "Member",
                lead: (
                  <Avatar size={32} className="accent-ember">
                    S
                  </Avatar>
                ),
              },
            ])}
          />
        </Cell>
        <Cell caption="A status chip (short names only), a count">
          <Column
            title="With a mark"
            groups={single([
              {
                id: "hall",
                title: "Hall",
                description: "Tablet",
                lead: iconLead(DeviceTablet),
                end: (
                  <Chip kind="success" dot>
                    Online
                  </Chip>
                ),
              },
              {
                id: "loft",
                title: "Loft",
                description: "Tablet",
                lead: iconLead(DeviceTablet),
                end: <Chip dot>Offline</Chip>,
              },
              {
                id: "alerts",
                title: "Alerts",
                description: "New this week",
                lead: iconLead(Bell),
                end: <Count value={4} />,
              },
            ])}
          />
        </Cell>
      </Opts>
    </Stage>
  );
}

function Groups() {
  return (
    <Stage>
      <Cell caption="Two groups">
        <Column
          title="Devices"
          selectedId="kitchen"
          groups={[
            {
              id: "household",
              label: "Household",
              items: [
                devices.kitchen,
                { ...devices.livingRoom, id: "hall", title: "Hall tablet" },
              ],
            },
            {
              id: "personal",
              label: "Personal",
              items: [devices.office, devices.mayasPhone],
            },
          ]}
        />
      </Cell>
    </Stage>
  );
}

const longList: ListColumnItem[] = [1, 2, 3, 4, 5, 6, 7, 8].map((number) => ({
  id: `tablet-${number}`,
  title: `Tablet ${number}`,
  description: "Online · Household tablet",
  lead: iconLead(DeviceTablet),
  end: <Dot kind="success" />,
}));

function TheAddButton() {
  return (
    <Stage>
      <Opts>
        <Cell caption="The button rests at the foot">
          <Column
            height={500}
            title="Devices"
            selectedId="kitchen"
            addLabel="Add a device"
            groups={[
              waitingGroup,
              {
                id: "all",
                label: "All devices",
                items: [
                  devices.kitchen,
                  devices.livingRoom,
                  devices.office,
                  devices.mayasPhone,
                ],
              },
            ]}
          />
        </Cell>
        <Cell caption="A long list scrolls under it">
          <Column
            height={500}
            title="Devices"
            addLabel="Add a device"
            groups={[{ id: "all", label: "All devices", items: longList }]}
          />
        </Cell>
      </Opts>
    </Stage>
  );
}

function GroupWaiting() {
  return (
    <Stage>
      <Cell caption="Two wait; one is chosen">
        <Column
          title="Devices"
          selectedId="sams-phone"
          addLabel="Add a device"
          groups={[
            {
              ...waitingGroup,
              items: [devices.bedroom, devices.samsPhone],
            },
            { id: "all", label: "All devices", items: [devices.kitchen] },
          ]}
        />
      </Cell>
    </Stage>
  );
}

function LockedItem() {
  return (
    <Stage>
      <Cell caption="Locked items; one chosen">
        <Column
          title="Settings"
          selectedId="display"
          groups={single([
            {
              id: "voice",
              title: "Voice",
              description: "Set by an admin",
              locked: true,
            },
            { id: "wake", title: "Wake word", description: "Juno" },
            {
              id: "display",
              title: "Display",
              description: "Dim at night",
              locked: true,
            },
          ])}
        />
      </Cell>
    </Stage>
  );
}

function States() {
  const tablet = (id: string, title: string, description: string) => ({
    id,
    title,
    description,
    lead: iconLead(DeviceTablet),
  });
  return (
    <Stage>
      <Cell caption="The states">
        <Column
          title="Devices"
          selectedId="kitchen"
          addLabel="Add a device"
          groups={single([
            tablet("kitchen", "Kitchen tablet", "Chosen"),
            { ...tablet("hall", "Hall tablet", "Hover"), state: "hover" },
            {
              ...tablet("garage", "Garage tablet", "Pressed"),
              state: "pressed",
            },
            { ...tablet("porch", "Porch tablet", "Focus"), state: "focus" },
            {
              ...tablet("loft", "Loft tablet", "Chosen, hover"),
              state: "hover",
              chosen: true,
            },
          ])}
        />
      </Cell>
    </Stage>
  );
}

function Empty() {
  return (
    <Stage>
      <Cell caption="Nothing in the list">
        <Column
          height={300}
          title="Devices"
          addLabel="Add a device"
          emptyLine="No devices yet. Add the first one."
          groups={[]}
        />
      </Cell>
    </Stage>
  );
}

const wakeResults = [
  {
    id: "listen",
    icon: Devices,
    title: "Listen for the wake word",
    path: ["Devices", "Kitchen tablet", "Listening"],
  },
  {
    id: "volume",
    icon: Devices,
    title: "Wake word volume",
    path: ["Devices", "Kitchen tablet", "Sounds"],
  },
  {
    id: "word",
    icon: DeviceMobile,
    title: "Wake word",
    path: ["Assistants", "Juno"],
  },
  {
    id: "sensitivity",
    icon: DeviceMobile,
    title: "Sensitivity of the wake word",
    path: ["Assistants", "Juno", "Listening"],
  },
  {
    id: "model",
    icon: Microphone,
    title: "Wake word model",
    path: ["Speech"],
  },
];

function SearchResults({ width }: { width: number | string }) {
  return (
    <div className="compact">
      <Stage>
        <Slice width={width}>
          <SideBar
            groups={adminGroups()}
            selectedId="devices"
            searchPlaceholder="Search settings"
            searchValue="wake"
            onSearchChange={choose}
            person={adminPerson}
          />
          <ListResults query="wake" results={wakeResults} onChoose={choose} />
        </Slice>
      </Stage>
    </div>
  );
}

function LongNames() {
  return (
    <Stage>
      <Cell caption="Cut with dots">
        <Column
          title="Devices"
          selectedId="alex"
          addLabel="Add a device"
          groups={single([
            {
              id: "alex",
              title: "Alex and Maya’s very long kitchen tablet name",
              description:
                "Household tablet in the kitchen next to the back door",
              lead: iconLead(DeviceTablet),
              end: <Dot kind="success" />,
            },
            {
              id: "another",
              title: "Another tablet with a long name too",
              description: "Waiting · Household tablet",
              lead: iconLead(DeviceTablet),
              end: <Dot kind="warning" />,
            },
            {
              id: "locked",
              title: "A locked item with a very long title that is cut",
              description: "Set by an admin",
              locked: true,
            },
          ])}
        />
      </Cell>
    </Stage>
  );
}

function ThreeColumnsWide({ width }: { width: number | string }) {
  return (
    <div className="flex flex-col gap-3">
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
              addLabel="Add a device"
              onSelect={choose}
              groups={[
                waitingGroup,
                {
                  id: "all",
                  label: "All devices",
                  items: [devices.kitchen, devices.livingRoom],
                },
              ]}
            />
            <QuietColumn />
          </Slice>
        </Stage>
      </div>
    </div>
  );
}

function TwoColumnsMedium({ width }: { width: number }) {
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

function RoomyAndCompactColumns() {
  const column = (
    <Column
      height={480}
      title="Devices"
      selectedId="kitchen"
      addLabel="Add a device"
      groups={deviceGroups()}
    />
  );
  return (
    <div className="flex flex-col gap-3">
      <Stage>
        <Cell caption="Roomy">{column}</Cell>
      </Stage>
      <div className="compact">
        <Stage>
          <Cell caption="Compact">{column}</Cell>
        </Stage>
      </div>
    </div>
  );
}

export const WholePage: Story = {
  name: "Whole page",
  render: () => (
    <PageColumn>
      <Section title="Kinds of item">
        <KindsOfItem />
      </Section>
      <Section title="Groups">
        <Groups />
      </Section>
      <Section title="The add button">
        <TheAddButton />
      </Section>
      <Section title="A group waiting for approval">
        <GroupWaiting />
      </Section>
      <Section title="A locked item">
        <LockedItem />
      </Section>
      <Section title="Chosen, hover, pressed and focus">
        <States />
      </Section>
      <Section title="Empty">
        <Empty />
      </Section>
      <Section title="Search results">
        <SearchResults width="100%" />
      </Section>
      <Section title="Long names">
        <LongNames />
      </Section>
      <Section title="In three columns, wide">
        <ThreeColumnsWide width="100%" />
      </Section>
      <Section title="In two columns, medium">
        <TwoColumnsMedium width={760} />
      </Section>
      <Section title="Roomy and compact">
        <RoomyAndCompactColumns />
      </Section>
    </PageColumn>
  ),
};

export const KindsOfItemStory: Story = {
  name: "Kinds of item",
  render: () => <KindsOfItem />,
};

export const GroupsStory: Story = {
  name: "Groups",
  render: () => <Groups />,
};

export const TheAddButtonStory: Story = {
  name: "The add button",
  render: () => <TheAddButton />,
};

export const AGroupWaitingForApproval: Story = {
  name: "A group waiting for approval",
  render: () => <GroupWaiting />,
};

export const ALockedItem: Story = {
  name: "A locked item",
  render: () => <LockedItem />,
};

export const ChosenHoverPressedAndFocus: Story = {
  name: "Chosen, hover, pressed and focus",
  render: () => <States />,
};

export const EmptyStory: Story = {
  name: "Empty",
  render: () => <Empty />,
};

export const SearchResultsStory: Story = {
  name: "Search results",
  render: () => <SearchResults width={1000} />,
};

export const LongNamesStory: Story = {
  name: "Long names",
  render: () => <LongNames />,
};

export const InThreeColumnsWide: Story = {
  name: "In three columns, wide",
  render: () => <ThreeColumnsWide width={1000} />,
};

export const InTwoColumnsMedium: Story = {
  name: "In two columns, medium",
  render: () => <TwoColumnsMedium width={760} />,
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => <RoomyAndCompactColumns />,
};
