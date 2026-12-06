import {
  Alarm,
  ArrowRight,
  Bell,
  Check,
  Envelope,
  House,
  ListChecks,
  ShieldCheck,
  Sparkle,
  Timer,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Button } from "../../../core/button/Button";
import { Icon } from "../../../core/icon/Icon";
import { Hint, Hints } from "../../../core/key/Key";
import { Menu, MenuHeading, MenuItem } from "../../../core/menu/Menu";
import { RowTime } from "../../../core/row/Row";
import { StoryGrid } from "../../../core/story/StoryGrid";
import { Cell, Cells } from "../../../core/story/stories";
import { Backdrop, Glass, Surface } from "../../../core/surface/Surface";
import { WaitingToSendMark } from "../quiet-states/QuietStates";
import {
  NotificationDay,
  NotificationItem,
  NotificationList,
  NotificationListHead,
  NotificationListQuiet,
  NotificationSection,
  RefusedChange,
  SnoozedLine,
} from "./NotificationList";

const meta: Meta<typeof NotificationList> = {
  title: "Composed/Notification list",
  component: NotificationList,
};
export default meta;
type Story = StoryObj<typeof NotificationList>;

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    active: ['[data-state="active"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

const open = () => {};

// A plain page (wide) holds plain cards; a narrow screen floats glass cards over the backdrop.
function Page({
  wide,
  width,
  children,
}: {
  wide?: boolean;
  width: number;
  children: ReactNode;
}) {
  return wide ? (
    <Surface className="p-4" style={{ width }}>
      {children}
    </Surface>
  ) : (
    <Backdrop className="rounded-xl p-3" style={{ width }}>
      {children}
    </Backdrop>
  );
}

const asks = (plain?: boolean, fresh?: boolean) => (
  <NotificationItem
    plain={plain}
    fresh={fresh}
    onClick={open}
    leading={<Icon icon={Sparkle} />}
    title="Add milk to the shopping list?"
    description="Juno asks"
    end={
      <>
        <Button size="small" kind="primary">
          Add
        </Button>
        <Button size="small">No</Button>
      </>
    }
  />
);

const pasta = (plain?: boolean) => (
  <NotificationItem
    plain={plain}
    onClick={open}
    leading={<Icon icon={Timer} />}
    title="Pasta"
    description="Ends at 18:40"
    end={<Button size="small">Pause</Button>}
  />
);

const bin = (plain?: boolean) => (
  <NotificationItem
    plain={plain}
    onClick={open}
    leading={<Icon icon={Bell} />}
    title="Bin day is tomorrow"
    description="Reminder, 08:00"
    end={<RowTime>now</RowTime>}
  />
);

const email = (plain?: boolean) => (
  <NotificationItem
    plain={plain}
    onClick={open}
    leading={<Icon icon={Envelope} />}
    title="Saturday plans"
    description="New email from Jo"
    end={<RowTime>12 m</RowTime>}
  />
);

const shopping = (plain?: boolean) => (
  <NotificationItem
    plain={plain}
    onClick={open}
    leading={<Icon icon={ListChecks} />}
    title="Shopping list"
    description="Sam added milk"
    end={<RowTime>1 h</RowTime>}
  />
);

const settled = (plain?: boolean) => (
  <NotificationSection title="Settled" byDay>
    <NotificationDay label="Today">
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={ShieldCheck} />}
        title="Backup"
        description="Finished without errors"
        end={<RowTime>9:12</RowTime>}
      />
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={Sparkle} />}
        title="Add bread to the list?"
        description="Juno asked. You said yes."
        end={<RowTime>8:40</RowTime>}
      />
    </NotificationDay>
    <NotificationDay label="Yesterday">
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={Timer} />}
        title="Pasta"
        description="Done at 18:40"
        end={<RowTime>18:52</RowTime>}
      />
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={Envelope} />}
        title="Dinner on Sunday"
        description="New email from Mia"
        end={<RowTime>13:05</RowTime>}
      />
    </NotificationDay>
    <NotificationDay label="Friday 27 November">
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={Bell} />}
        title="Water the plants"
        description="Reminder, 17:00"
        end={<RowTime>17:01</RowTime>}
      />
    </NotificationDay>
  </NotificationSection>
);

const sections = (plain?: boolean) => (
  <NotificationList wide={plain}>
    <NotificationSection title="Needs attention" attention>
      {asks(plain)}
      {bin(plain)}
      {email(plain)}
    </NotificationSection>
    <NotificationSection title="Being worked on">
      {pasta(plain)}
      <NotificationItem
        plain={plain}
        onClick={open}
        leading={<Icon icon={ListChecks} />}
        title="Shopping list"
        description={<WaitingToSendMark />}
        end={<RowTime>now</RowTime>}
      />
      <NotificationItem
        plain={plain}
        dimmed
        onClick={open}
        leading={<Icon icon={Bell} />}
        title="Call the dentist"
        description={<SnoozedLine kind="Reminder" until="8:00" />}
        end={<RowTime>8:00</RowTime>}
      />
    </NotificationSection>
    {settled(plain)}
  </NotificationList>
);

export const TheThreeSectionsWide: Story = {
  name: "The three sections, wide",
  render: () => (
    <div className="compact">
      <Page wide width={560}>
        <NotificationListHead
          icon={<Icon icon={House} />}
          title="Overview"
          count={3}
          sentence="Questions, reminders and what is running."
        />
        {sections(true)}
      </Page>
    </div>
  ),
};

export const TheThreeSectionsNarrow: Story = {
  name: "The three sections, narrow: the Overview",
  render: () => (
    <Page width={320}>
      <NotificationList>
        <NotificationSection title="Needs attention" attention>
          {asks()}
          {bin()}
        </NotificationSection>
        <NotificationSection title="Being worked on">
          {pasta()}
        </NotificationSection>
        {settled()}
      </NotificationList>
    </Page>
  ),
};

export const EachKindOfItem: Story = {
  name: "Each kind of item",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Glass className="rounded-xl p-3" style={{ width: 440 }}>
        <NotificationList>
          {asks(true)}
          {pasta(true)}
          {bin(true)}
          {email(true)}
          {shopping(true)}
        </NotificationList>
      </Glass>
    </Backdrop>
  ),
};

export const Snoozed: Story = {
  render: () => (
    <Cells align="top">
      <Cell caption="While snoozed: dimmed, in Being worked on">
        <Page wide width={400}>
          <NotificationList>
            <NotificationItem
              plain
              dimmed
              onClick={open}
              leading={<Icon icon={Bell} />}
              title="Call the dentist"
              description={<SnoozedLine kind="Reminder" until="8:00" />}
              end={<RowTime>8:00</RowTime>}
            />
            <NotificationItem
              plain
              dimmed
              onClick={open}
              leading={<Icon icon={Envelope} />}
              title="Tickets for Friday"
              description={<SnoozedLine kind="Email" until="8:00" />}
              end={<RowTime>8:00</RowTime>}
            />
            <NotificationItem
              plain
              dimmed
              onClick={open}
              leading={<Icon icon={Sparkle} />}
              title="Move the dentist to Monday?"
              description={<SnoozedLine kind="Question" until="8:00" />}
              end={<RowTime>8:00</RowTime>}
            />
          </NotificationList>
        </Page>
      </Cell>
      <Cell caption="Back at 8:00: in Needs attention">
        <Page wide width={400}>
          <NotificationItem
            plain
            onClick={open}
            leading={<Icon icon={Bell} />}
            title="Call the dentist"
            description="Reminder, 08:00"
            end={<RowTime>now</RowTime>}
          />
        </Page>
      </Cell>
    </Cells>
  ),
};

export const WaitingToSend: Story = {
  name: "Waiting to send",
  render: () => (
    <Page wide width={400}>
      <NotificationSection title="Being worked on">
        <NotificationItem
          plain
          onClick={open}
          leading={<Icon icon={ListChecks} />}
          title="Milk"
          description={<WaitingToSendMark />}
          end={<RowTime>now</RowTime>}
        />
      </NotificationSection>
    </Page>
  ),
};

export const SettledADayLabel: Story = {
  name: "Settled, a label for each day",
  render: () => (
    <Cells align="top">
      <Cell caption="Wide, plain cards">
        <Page wide width={440}>
          {settled(true)}
        </Page>
      </Cell>
      <Cell caption="Narrow, glass cards">
        <Page width={300}>{settled()}</Page>
      </Cell>
    </Cells>
  ),
};

export const AnEmptySectionAndAllEmpty: Story = {
  name: "An empty section, and all empty",
  render: () => (
    <Cells align="top">
      <Cell caption="One section empty">
        <Page wide width={440}>
          <NotificationList>
            <NotificationSection title="Needs attention" attention />
            <NotificationSection title="Being worked on">
              {pasta(true)}
            </NotificationSection>
          </NotificationList>
        </Page>
      </Cell>
      <Cell caption="All empty">
        <Surface className="flex h-[240px] w-[360px] max-w-full flex-col">
          <NotificationListQuiet />
        </Surface>
      </Cell>
    </Cells>
  ),
};

export const TheNewChip: Story = {
  name: "The New chip",
  render: () => (
    <Cells align="top">
      <Cell caption="Wide, plain">
        <Page wide width={400}>
          {asks(true, true)}
        </Page>
      </Cell>
      <Cell caption="Narrow, glass">
        <Page width={320}>{asks(false, true)}</Page>
      </Cell>
    </Cells>
  ),
};

export const RowStates: Story = {
  name: "Row states",
  parameters: pseudo,
  render: () => (
    <Page wide width={440}>
      <NotificationList>
        <Cell caption="Hover">
          <NotificationItem
            plain
            data-state="hover"
            onClick={open}
            leading={<Icon icon={Bell} />}
            title="Bin day is tomorrow"
            description="Reminder, 08:00"
            end={<RowTime>now</RowTime>}
          />
        </Cell>
        <Cell caption="Pressed">
          <NotificationItem
            plain
            data-state="active"
            onClick={open}
            leading={<Icon icon={Bell} />}
            title="Bin day is tomorrow"
            description="Reminder, 08:00"
            end={<RowTime>now</RowTime>}
          />
        </Cell>
        <Cell caption="Selected: the row a menu belongs to">
          <NotificationItem
            plain
            selected
            onClick={open}
            leading={<Icon icon={Bell} />}
            title="Bin day is tomorrow"
            description="Reminder, 08:00"
            end={<RowTime>now</RowTime>}
          />
        </Cell>
      </NotificationList>
    </Page>
  ),
};

export const Keyboard: Story = {
  parameters: pseudo,
  render: () => (
    <div className="compact">
      <Backdrop className="rounded-xl p-6">
        <Glass className="rounded-xl p-3" style={{ width: 480 }}>
          <NotificationList>
            <NotificationItem
              plain
              className="outline-solid outline-accent outline-focus outline-offset-[-2px]"
              onClick={open}
              leading={<Icon icon={Sparkle} />}
              title="Add milk to the shopping list?"
              description="Juno asks"
              end={
                <>
                  <Button size="small" kind="primary">
                    Add
                  </Button>
                  <Button size="small">No</Button>
                </>
              }
            />
            {bin(true)}
            {email(true)}
          </NotificationList>
          <Hints className="px-[0]">
            <Hint keys="Enter">opens</Hint>
            <Hint keys={["Ctrl", "D"]}>settles</Hint>
            <Hint keys={["Ctrl", "L"]}>later</Hint>
          </Hints>
        </Glass>
      </Backdrop>
    </div>
  ),
};

export const MovingAnItemByHand: Story = {
  name: "Moving an item by hand: its menu",
  parameters: pseudo,
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className="relative h-[270px] w-[640px]">
        <Glass className="rounded-xl p-3" style={{ width: 440 }}>
          <NotificationList>
            <NotificationItem
              plain
              selected
              onClick={open}
              leading={<Icon icon={Bell} />}
              title="Bin day is tomorrow"
              description="Reminder, 08:00"
              end={<RowTime>now</RowTime>}
            />
            {email(true)}
          </NotificationList>
        </Glass>
        <div className="absolute top-[84px] left-[196px] z-[2]">
          <Menu label="Item" className="w-[200px]">
            <MenuItem icon={<Icon icon={Alarm} small />}>
              Snooze until later
            </MenuItem>
            <MenuItem icon={<Icon icon={Check} small />}>
              Mark as settled
            </MenuItem>
            <MenuItem
              data-state="hover"
              icon={<Icon icon={ArrowRight} small />}
            >
              Move to…
            </MenuItem>
          </Menu>
        </div>
        <div className="absolute top-[100px] left-[426px] z-[2]">
          <Menu label="Move to" className="w-[180px]">
            <MenuHeading>Move to</MenuHeading>
            <MenuItem className="[font-weight:600]!">Needs attention</MenuItem>
            <MenuItem>Being worked on</MenuItem>
            <MenuItem>Settled</MenuItem>
          </Menu>
        </div>
      </div>
    </Backdrop>
  ),
};

export const ARefusedChange: Story = {
  name: "A refused change",
  render: () => (
    <Cells align="top">
      <Cell caption="Wide, plain">
        <Page wide width={400}>
          <NotificationSection title="Needs attention" attention>
            <RefusedChange
              plain
              icon={<Icon icon={ListChecks} />}
              thing="Milk"
              person="Sam"
              time="2 m"
              yours="2 litres"
              stands="1 litre"
            />
            {asks(true)}
          </NotificationSection>
        </Page>
      </Cell>
      <Cell caption="Narrow, glass">
        <Page width={320}>
          <NotificationSection title="Needs attention" attention>
            <RefusedChange
              icon={<Icon icon={ListChecks} />}
              thing="Milk"
              person="Sam"
              time="2 m"
              yours="2 litres"
              stands="1 litre"
            />
          </NotificationSection>
        </Page>
      </Cell>
    </Cells>
  ),
};

export const TheHeadOfTheList: Story = {
  name: "The head of the list on a wide screen",
  render: () => (
    <Cells align="top">
      <Cell caption="Three need you">
        <div className="compact">
          <Surface className="w-[560px] max-w-full p-4">
            <NotificationListHead
              icon={<Icon icon={House} />}
              title="Overview"
              count={3}
              sentence="Questions, reminders and what is running."
            />
          </Surface>
        </div>
      </Cell>
      <Cell caption="Nothing needs you: no chip">
        <div className="compact">
          <Surface className="w-[560px] max-w-full p-4">
            <NotificationListHead
              icon={<Icon icon={House} />}
              title="Overview"
              sentence="Questions, reminders and what is running."
            />
          </Surface>
        </div>
      </Cell>
    </Cells>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <Cells align="top">
      <Cell caption="Roomy">
        <Page wide width={420}>
          <NotificationList>
            {asks(true)}
            {pasta(true)}
            {bin(true)}
          </NotificationList>
        </Page>
      </Cell>
      <Cell caption="Compact">
        <div className="compact">
          <Page wide width={420}>
            <NotificationList>
              {asks(true)}
              {pasta(true)}
              {bin(true)}
            </NotificationList>
          </Page>
        </div>
      </Cell>
    </Cells>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Cells align="top">
      <div className="compact">
        <Page wide width={560}>
          <NotificationListHead
            icon={<Icon icon={House} />}
            title="Overview"
            count={2}
            sentence="Questions, reminders and what is running."
          />
          <NotificationList wide>
            <NotificationSection title="Needs attention" attention>
              <RefusedChange
                plain
                icon={<Icon icon={ListChecks} />}
                thing="Milk"
                person="Sam"
                time="2 m"
                yours="2 litres"
                stands="1 litre"
              />
              {asks(true)}
            </NotificationSection>
            <NotificationSection title="Being worked on">
              {pasta(true)}
            </NotificationSection>
            {settled(true)}
          </NotificationList>
        </Page>
      </div>
    </Cells>
  ),
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Glass className="p-3">
        <NotificationList>
          <NotificationSection title="Needs attention" attention>
            {asks(true)}
          </NotificationSection>
          <NotificationSection title="Being worked on" />
          <NotificationDay label="Today">{bin(true)}</NotificationDay>
        </NotificationList>
      </Glass>
    </StoryGrid>
  ),
};
