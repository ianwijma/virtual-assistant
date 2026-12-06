import {
  Bell,
  ClockCounterClockwise,
  Desktop,
  DeviceMobile,
  Devices,
  DeviceTablet,
  ListChecks,
  SpeakerHigh,
  Users,
  X,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useEffect, useRef } from "react";
import { Avatar } from "../../../core/avatar/Avatar";
import { Button } from "../../../core/button/Button";
import { PersonChip } from "../../../core/chip/Chip";
import { Icon, IconBox } from "../../../core/icon/Icon";
import { List, Row, RowTime } from "../../../core/row/Row";
import { cx } from "../../../core/shared/hooks";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Scrim } from "../../../core/surface/Surface";
import { PersonMenu } from "./PersonMenu";
import {
  AccountSwitch,
  type AccountSwitchProps,
  PersonAsk,
  PersonChoices,
  type PersonChoicesProps,
} from "./PersonPicker";
import type { PickerChoice } from "./person-picker";

const meta: Meta<typeof PersonChoices> = {
  title: "Tools/Person Picker",
  component: PersonChoices,
};
export default meta;
type Story = StoryObj<typeof PersonChoices>;

// ---------------------------------------------------------------- the people

const alex: PickerChoice = {
  id: "alex",
  name: "Alex",
  initial: "A",
  accentClass: "accent-tide",
  photo: true,
};
const alexSignedIn: PickerChoice = { ...alex, signedIn: true };
const sam: PickerChoice = {
  id: "sam",
  name: "Sam",
  initial: "S",
  accentClass: "accent-ember",
};
const jo: PickerChoice = {
  id: "jo",
  name: "Jo",
  initial: "J",
  accentClass: "accent-aurora",
};
const robin: PickerChoice = {
  id: "robin",
  name: "Robin",
  initial: "R",
  accentClass: "accent-blossom",
};
const kit: PickerChoice = {
  id: "kit",
  name: "Kit",
  initial: "K",
  accentClass: "accent-cherry",
};
const mia: PickerChoice = {
  id: "mia",
  name: "Mia",
  initial: "M",
  accentClass: "accent-moss",
};
const guest: PickerChoice = { id: "guest", name: "Guest", guest: true };
const longName: PickerChoice = {
  id: "alexandria",
  name: "Alexandria-Marguerite",
  initial: "A",
  accentClass: "accent-moss",
};

const fourteen: PickerChoice[] = [
  alexSignedIn,
  sam,
  jo,
  robin,
  kit,
  mia,
  { id: "noor", name: "Noor", initial: "N", accentClass: "accent-tide" },
  { id: "theo", name: "Theo", initial: "T", accentClass: "accent-ember" },
  longName,
  { id: "ivo", name: "Ivo", initial: "I", accentClass: "accent-cherry" },
  { id: "lena", name: "Lena", initial: "L", accentClass: "accent-aurora" },
  { id: "ada", name: "Ada", initial: "A", accentClass: "accent-blossom" },
  { id: "finn", name: "Finn", initial: "F", accentClass: "accent-moss" },
  { id: "zoe", name: "Zoe", initial: "Z", accentClass: "accent-ember" },
];

const kitchenTablet: PickerChoice = {
  id: "kitchen",
  name: "Kitchen tablet",
  deviceIcon: <Icon icon={DeviceTablet} />,
};
const alexPhone: PickerChoice = {
  id: "phone",
  name: "Alex’s phone",
  deviceIcon: <Icon icon={DeviceMobile} />,
};
const livingRoom: PickerChoice = {
  id: "living",
  name: "Living room",
  deviceIcon: <Icon icon={SpeakerHigh} />,
};
const desktop: PickerChoice = {
  id: "desktop",
  name: "Desktop",
  deviceIcon: <Icon icon={Desktop} />,
};
const hallTablet: PickerChoice = {
  id: "hall",
  name: "Hall tablet",
  deviceIcon: <Icon icon={DeviceTablet} />,
  offline: true,
};
const devices = [kitchenTablet, alexPhone, livingRoom, desktop, hallTablet];

const trio = [alexSignedIn, sam, jo];
const noop = () => {};

// ---------------------------------------------------------------- stand-ins

// The window of the account switch: thick glass, 320 wide (this page only).
function Win({
  width = 320,
  fallback,
  children,
}: {
  width?: number;
  fallback?: "no-blur" | "solid";
  children: ReactNode;
}) {
  return (
    <Glass
      thick
      fallback={fallback}
      className="flex max-w-full flex-none flex-col overflow-hidden"
      style={{ width }}
    >
      {children}
    </Glass>
  );
}

// The ground of a pointer state: a marker the addon takes its still from.
const pseudo = {
  hover: ['[data-state="hover"] button'],
  active: ['[data-state="active"] button'],
  focusVisible: [
    '[data-state="focus"] button',
    '[data-focus="2"] [role="radio"]:nth-child(2)',
    '[data-focus="3"] [role="radio"]:nth-child(3)',
  ],
  focusWithin: ['div:has(> span > input[data-state="focus"])'],
};

// A gap of s-6 both ways, as the page's `tight` cells.
function TightCells({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-start gap-6">{children}</div>;
}

function OnThick({ children }: { children: ReactNode }) {
  return (
    <OnBackdrop>
      <Glass thick className="p-6">
        {children}
      </Glass>
    </OnBackdrop>
  );
}

// The passcode's Show button, pressed once, so a still can show "Hide".
function ShowOnMount({ children }: { children: ReactNode }) {
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    box.current
      ?.querySelector<HTMLButtonElement>('button[aria-label="Show password"]')
      ?.click();
  }, []);
  return (
    <span ref={box} className="contents">
      {children}
    </span>
  );
}

// A page with three cards behind a sheet (a stand-in for the card list).
function PageBehind() {
  const lifted =
    "[&>*]:opacity-0 bg-transparent! border-line! shadow-none! backdrop-filter-none!";
  return (
    <div className="p-3">
      <List kind="float">
        <Row
          float
          className={lifted}
          leading={
            <IconBox accent>
              <Icon icon={Users} small />
            </IconBox>
          }
          title="Who is this for?"
          description="Juno asks"
          end={
            <Button kind="primary" size="small">
              Choose
            </Button>
          }
        />
        <Row
          float
          leading={<Icon icon={ListChecks} small />}
          title="Shopping list"
          description="Sam added milk"
          end={<RowTime>1 h</RowTime>}
        />
        <Row
          float
          leading={<Icon icon={Bell} small />}
          title="Bin day is tomorrow"
          description="Reminder, 08:00"
          end={<RowTime>now</RowTime>}
        />
      </List>
    </div>
  );
}

// The screen a card opens over: a slice of it, with the page dimmed behind a
// sheet. The sheet is the sheet component's, not built here.
function Slice({
  width,
  height,
  lower,
  focusChoice,
  children,
}: {
  width: number;
  height: number;
  lower?: boolean;
  /** Which choice (counted from 1) shows the focus ring as a still. */
  focusChoice?: 2 | 3;
  children: ReactNode;
}) {
  return (
    <div
      data-focus={focusChoice}
      className="relative flex-none max-w-full overflow-hidden rounded-lg border border-solid border-line bg-bg"
      style={{ width, height }}
    >
      <PageBehind />
      <div
        className={cx(
          "absolute inset-[0px] z-[5] flex justify-center",
          lower ? "items-end" : "items-center p-3",
        )}
      >
        <Scrim
          className="absolute inset-[0px]"
          style={{ backdropFilter: "blur(calc(var(--s-1) * .75))" }}
        />
        <Glass
          thick
          className={cx(
            "relative flex max-h-full w-full flex-col gap-3 p-4",
            lower ? "border-b-0 pb-6" : "max-w-[384px]",
          )}
          style={
            lower ? { borderRadius: "var(--r-xl) var(--r-xl) 0 0" } : undefined
          }
        >
          {lower ? (
            <span className="-mt-1 h-1 w-8 flex-none self-center rounded-full bg-text-3" />
          ) : null}
          <Button
            kind="quiet"
            size="small"
            iconOnly
            aria-label="Close"
            icon={<X />}
            className="absolute! top-2 right-2 z-[1]"
          />
          {children}
        </Glass>
      </div>
    </div>
  );
}

function ClosedCard({
  icon,
  title,
  description,
  end,
  plain,
  dimmed,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  end?: ReactNode;
  plain?: boolean;
  dimmed?: boolean;
}) {
  return (
    <Row
      float
      dimmed={dimmed}
      className={plain ? "bg-surface!" : undefined}
      leading={<IconBox accent>{icon}</IconBox>}
      title={title}
      description={description}
      end={end}
    />
  );
}

const chooseButton = (
  <Button kind="primary" size="small">
    Choose
  </Button>
);

// ---------------------------------------------------------------- switch cells

type SwitchCellProps = Partial<AccountSwitchProps> & {
  caption: string;
  pseudoFocus?: boolean;
  width?: number;
};

function SwitchCell({
  caption,
  chosenId,
  passcode = "",
  pseudoFocus,
  width,
  ...rest
}: SwitchCellProps) {
  return (
    <Cell caption={caption}>
      <Win width={width}>
        <AccountSwitch
          people={trio}
          chosenId={chosenId}
          passcode={passcode}
          autoFocusPasscode={false}
          passcodeAttributes={
            pseudoFocus ? { "data-state": "focus" } : undefined
          }
          onChoose={noop}
          {...rest}
        />
      </Win>
    </Cell>
  );
}

const typed = "12345678";

export const TheAccountSwitch: Story = {
  name: "The account switch",
  parameters: { pseudo },
  render: () => (
    <OnBackdrop align="top">
      <SwitchCell caption="Nobody chosen yet" />
      <SwitchCell
        caption="Sam chosen, passcode empty"
        chosenId="sam"
        pseudoFocus
      />
      <SwitchCell
        caption="Typed: the dots, Sign in on"
        chosenId="sam"
        passcode={typed}
        pseudoFocus
      />
      <Cell caption="Shown: the button says Hide">
        <Win>
          <ShowOnMount>
            <AccountSwitch
              people={trio}
              chosenId="jo"
              passcode="maple-garden-23"
              autoFocusPasscode={false}
              passcodeAttributes={{ "data-state": "focus" }}
            />
          </ShowOnMount>
        </Win>
      </Cell>
      <SwitchCell
        caption="Wrong passcode"
        chosenId="sam"
        passcode={typed}
        passcodeError="That passcode is not right."
      />
      <SwitchCell
        caption="Signing in: the rest waits"
        chosenId="sam"
        passcode={typed}
        waiting
      />
    </OnBackdrop>
  ),
};

// ---------------------------------------------------------------- states

function StateCell({
  caption,
  choice,
  chosen,
  locked,
  state,
}: {
  caption: string;
  choice: PickerChoice;
  chosen?: boolean;
  locked?: boolean;
  state?: "hover" | "active" | "focus";
}) {
  return (
    <Cell caption={caption}>
      <div data-state={state}>
        <PersonChoices
          choices={[choice]}
          chosenIds={chosen ? [choice.id] : []}
          locked={locked}
        />
      </div>
    </Cell>
  );
}

export const OneChoiceInItsStates: Story = {
  name: "One choice, in its states",
  parameters: { pseudo },
  render: () => (
    <OnThick>
      <TightCells>
        <StateCell caption="Rest, a photo" choice={alex} />
        <StateCell caption="Rest, a letter" choice={sam} />
        <StateCell caption="Pointed at" choice={sam} state="hover" />
        <StateCell caption="Pressed" choice={sam} state="active" />
        <StateCell caption="Focus" choice={sam} state="focus" />
        <StateCell caption="Chosen" choice={sam} chosen />
        <StateCell caption="Chosen, focus" choice={sam} chosen state="focus" />
        <StateCell caption="Signed in" choice={alexSignedIn} />
        <StateCell
          caption="Signed in and chosen"
          choice={alexSignedIn}
          chosen
        />
        <StateCell caption="Guest" choice={guest} />
        <StateCell caption="Guest, chosen" choice={guest} chosen />
        <StateCell caption="Waiting" choice={mia} locked />
      </TightCells>
    </OnThick>
  ),
};

// ---------------------------------------------------------------- menu

const menuPeople = [alexSignedIn, sam, jo];

// A stand-in for the side bar (the side bar's own component is elsewhere).
function SideBarStandIn() {
  return (
    <Glass className="flex h-full w-full flex-col rounded-none! border-0">
      <div className="flex flex-1 flex-col gap-1 p-2">
        <span className="type-caption px-3 pt-3 pb-1 text-text-2 uppercase">
          Home
        </span>
        <div className="flex flex-col gap-[2px] [&_.type-body]:type-label [&_.type-body]:[font-weight:500]">
          <Row
            leading={<Icon icon={Bell} small />}
            title="Notifications"
            className="min-h-control! py-0! pl-3!"
          />
          <Row
            leading={<Icon icon={ClockCounterClockwise} small />}
            title="Timeline"
            className="min-h-control! py-0! pl-3!"
          />
          <Row
            leading={<Icon icon={ListChecks} small />}
            title="Lists"
            className="min-h-control! py-0! pl-3!"
          />
        </div>
      </div>
      <div className="flex border-0 border-line border-t border-solid p-2">
        <span
          data-state="focus"
          className="flex w-full items-center gap-3 rounded-sm px-2 py-1 type-label outline-focus outline-solid outline-accent [font-weight:600] [outline-offset:calc(var(--focus-ring)*-1)]"
        >
          <Avatar size={32} photo className="accent-tide" />
          Alex
        </span>
      </div>
    </Glass>
  );
}

export const TheMenuForm: Story = {
  name: "The menu form",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Above the side bar's person">
        <div
          className="relative flex-none overflow-hidden rounded-lg border border-solid border-line bg-bg"
          style={{ width: 260, height: 470 }}
        >
          <SideBarStandIn />
          <PersonMenu
            people={menuPeople}
            signedInId="alex"
            guest
            fill
            className="absolute right-2 bottom-16 left-2 z-[3]"
          />
        </div>
      </Cell>
    </OnBackdrop>
  ),
};

// ---------------------------------------------------------------- cards

function PersonSheet({
  caption,
  chosenIds,
  several,
  choices = [alex, sam, jo],
  lower = true,
  width = 320,
  height = 560,
  focusChoice,
}: {
  caption: string;
  chosenIds: string[];
  several?: boolean;
  choices?: PickerChoice[];
  lower?: boolean;
  width?: number;
  height?: number;
  focusChoice?: 2 | 3;
}) {
  return (
    <Cell caption={caption}>
      <Slice
        width={width}
        height={height}
        lower={lower}
        focusChoice={focusChoice}
      >
        <PersonAsk
          title="Who is this for?"
          icon={<Icon icon={Users} small />}
          choices={choices}
          chosenIds={chosenIds}
          several={several}
        />
      </Slice>
    </Cell>
  );
}

function DeviceSheet({
  caption,
  chosenIds,
  several,
  lower = true,
  width = 320,
  height = 560,
  focusChoice,
}: {
  caption: string;
  chosenIds: string[];
  several?: boolean;
  lower?: boolean;
  width?: number;
  height?: number;
  focusChoice?: 2 | 3;
}) {
  return (
    <Cell caption={caption}>
      <Slice
        width={width}
        height={height}
        lower={lower}
        focusChoice={focusChoice}
      >
        <PersonAsk
          title="Send to which device?"
          icon={<Icon icon={Devices} small />}
          kind="device"
          choices={devices}
          chosenIds={chosenIds}
          several={several}
        />
      </Slice>
    </Cell>
  );
}

function CardStack({
  title,
  icon,
  answered,
  answeredEnd,
  several,
}: {
  title: string;
  icon: ReactNode;
  answered: string;
  answeredEnd?: ReactNode;
  several?: ReactNode;
}) {
  return (
    <div className="flex w-[380px] max-w-full flex-col gap-2">
      <Caption>Closed, over the backdrop</Caption>
      <ClosedCard
        icon={icon}
        title={title}
        description="Juno asks"
        end={chooseButton}
      />
      {answeredEnd === undefined ? null : (
        <>
          <Caption>Closed, in a chat</Caption>
          <ClosedCard
            plain
            icon={icon}
            title={title}
            description="Juno asks"
            end={chooseButton}
          />
          <Caption>Answered, settled</Caption>
          <ClosedCard
            dimmed
            icon={icon}
            title={title}
            description={answered}
            end={answeredEnd}
          />
          {several ? (
            <>
              <Caption>Answered, several</Caption>
              <ClosedCard
                dimmed
                icon={icon}
                title={title}
                description={answered}
                end={several}
              />
            </>
          ) : null}
        </>
      )}
    </div>
  );
}

function Caption({ children }: { children: ReactNode }) {
  return (
    <span className="font-body [font-weight:500] text-[11px] leading-[14px] text-text-2">
      {children}
    </span>
  );
}

export const InACardWhoIsThisFor: Story = {
  name: "In a card: Who is this for?",
  parameters: { pseudo },
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop align="top">
        <CardStack
          title="Who is this for?"
          icon={<Icon icon={Users} small />}
          answered="Answered"
          answeredEnd={
            <PersonChip name="Sam" initial="S" className="accent-ember" />
          }
          several={
            <span className="inline-flex">
              <Avatar size={24} photo className="accent-tide" />
              <Avatar size={24} className="-ml-2 accent-ember">
                S
              </Avatar>
            </span>
          }
        />
      </OnBackdrop>
      <OnBackdrop align="top">
        <PersonSheet caption="Opened, one chosen" chosenIds={["alex"]} />
        <PersonSheet
          caption="Several chosen: the same look, more than one"
          chosenIds={["alex", "sam"]}
          several
          choices={[alex, sam, jo, robin]}
        />
        <PersonSheet
          caption="With a guest, and a long name"
          chosenIds={["jo"]}
          choices={[
            alex,
            { ...longName, accentClass: "accent-moss" },
            jo,
            guest,
          ]}
        />
        <PersonSheet caption="Nothing chosen yet: Done is off" chosenIds={[]} />
        <PersonSheet
          caption="Focus on a choice"
          chosenIds={["jo"]}
          focusChoice={2}
        />
      </OnBackdrop>
    </div>
  ),
};

export const InACardSendToWhichDevice: Story = {
  name: "In a card: Send to which device?",
  parameters: { pseudo },
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop align="top">
        <div className="flex w-[380px] max-w-full flex-col gap-2">
          <Caption>Closed</Caption>
          <ClosedCard
            icon={<Icon icon={Devices} small />}
            title="Send to which device?"
            description="Juno asks"
            end={chooseButton}
          />
          <Caption>Answered</Caption>
          <ClosedCard
            dimmed
            icon={<Icon icon={Devices} small />}
            title="Send to which device?"
            description="Sent to Kitchen tablet"
          />
        </div>
      </OnBackdrop>
      <OnBackdrop align="top">
        <DeviceSheet
          caption="One chosen; the hall tablet is offline"
          chosenIds={["phone"]}
        />
        <DeviceSheet
          caption="Several chosen"
          chosenIds={["kitchen", "living"]}
          several
        />
        <DeviceSheet
          caption="Focus on a box"
          chosenIds={["desktop"]}
          focusChoice={3}
        />
        <DeviceSheet caption="Dark: one chosen" chosenIds={["kitchen"]} />
        <DeviceSheet
          caption="Dark: nothing chosen, Send is off"
          chosenIds={[]}
          several
        />
      </OnBackdrop>
    </div>
  ),
};

// ---------------------------------------------------------------- one component

export const OneComponentOrThree: Story = {
  name: "One component or three",
  render: () => (
    <OnThick>
      <TightCells>
        <Cell caption="Row form">
          <PersonChoices
            choices={[alexSignedIn, sam, guest]}
            chosenIds={["sam"]}
          />
        </Cell>
        <Cell caption="Menu form">
          <PersonMenu
            people={[alexSignedIn, sam]}
            signedInId="alex"
            guest
            heading={false}
          />
        </Cell>
        <Cell caption="Device variant">
          <PersonChoices
            choices={[kitchenTablet, desktop, hallTablet]}
            chosenIds={["kitchen"]}
          />
        </Cell>
      </TightCells>
    </OnThick>
  ),
};

// ---------------------------------------------------------------- many

function RowWin({
  choices,
  chosenIds,
  scrolls,
}: Pick<PersonChoicesProps, "choices" | "chosenIds" | "scrolls">) {
  return (
    <Win>
      <AccountSwitch
        people={choices}
        chosenId={chosenIds[0]}
        passcode=""
        withoutPasscode
        scrolls={scrolls}
      />
    </Win>
  );
}

export const ManyPeopleAndLongNames: Story = {
  name: "Many people, and long names",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Fourteen people: wraps, then scrolls">
        <RowWin choices={fourteen} chosenIds={["mia"]} scrolls />
      </Cell>
      <Cell caption="Five people: wraps to two lines">
        <RowWin choices={[alexSignedIn, sam, jo, robin, kit]} chosenIds={[]} />
      </Cell>
      <Cell caption="Long names are cut">
        <RowWin
          choices={[
            longName,
            {
              id: "max",
              name: "Maximiliaan",
              initial: "M",
              accentClass: "accent-ember",
            },
            guest,
          ]}
          chosenIds={["alexandria"]}
        />
      </Cell>
      <Cell caption="Dark: fourteen people">
        <RowWin choices={fourteen} chosenIds={["mia"]} scrolls />
      </Cell>
      <Cell caption="The menu: the list scrolls inside, the guest stays">
        <PersonMenu
          people={[
            {
              id: "alexandria",
              name: "Alexandria-Marguerite Vandenbroucke",
              initial: "A",
              accentClass: "accent-tide",
            },
            sam,
            jo,
            robin,
            kit,
            mia,
            {
              id: "noor",
              name: "Noor",
              initial: "N",
              accentClass: "accent-tide",
            },
            {
              id: "theo",
              name: "Theo",
              initial: "T",
              accentClass: "accent-ember",
            },
            {
              id: "lena",
              name: "Lena",
              initial: "L",
              accentClass: "accent-moss",
            },
            {
              id: "ivo",
              name: "Ivo",
              initial: "I",
              accentClass: "accent-cherry",
            },
          ]}
          signedInId="sam"
          guest
          scrolls
        />
      </Cell>
    </OnBackdrop>
  ),
};

// ---------------------------------------------------------------- narrow and wide

export const NarrowAndWide: Story = {
  name: "Narrow, and wide",
  render: () => (
    <OnBackdrop align="top">
      <PersonSheet
        caption="Wide: the centred sheet"
        chosenIds={["alex"]}
        choices={[alex, sam, jo, robin]}
        lower={false}
        width={760}
        height={400}
      />
      <DeviceSheet
        caption="Wide, dark: the device picker"
        chosenIds={["phone"]}
        lower={false}
        width={760}
        height={400}
      />
    </OnBackdrop>
  ),
};

// ---------------------------------------------------------------- density

const sam8 = { chosenId: "sam", passcode: typed, pseudoFocus: true };

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  parameters: { pseudo },
  render: () => (
    <OnBackdrop align="top">
      <SwitchCell caption="Compact: the account switch" {...sam8} />
      <Cell caption="Compact: the menu">
        <PersonMenu people={[sam, jo]} guest />
      </Cell>
      <Cell caption="Compact: devices">
        <PersonChoices
          choices={[kitchenTablet, desktop, hallTablet]}
          chosenIds={["kitchen"]}
        />
      </Cell>
      <SwitchCell caption="Roomy: the account switch" {...sam8} />
      <Cell caption="Roomy: the menu">
        <PersonMenu people={[sam, jo]} guest />
      </Cell>
    </OnBackdrop>
  ),
};

// ---------------------------------------------------------------- no blur

export const WhereBlurIsNotPossible: Story = {
  name: "Where blur is not possible",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur">
        <Win fallback="no-blur">
          <AccountSwitch
            people={trio}
            chosenId="sam"
            passcode={typed}
            autoFocusPasscode={false}
          />
        </Win>
      </Cell>
      <Cell caption="No blur: the menu">
        <PersonMenu
          people={[sam, jo]}
          guest
          className="backdrop-filter-none! bg-glass-flat!"
        />
      </Cell>
    </OnBackdrop>
  ),
};
