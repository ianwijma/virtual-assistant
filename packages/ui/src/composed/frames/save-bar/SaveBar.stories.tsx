import {
  Bell,
  ChatCircle,
  CloudSlash,
  House,
  ListChecks,
  SquaresFour,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { CSSProperties, ReactNode } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Icon } from "../../../core/icon/Icon";
import { cx } from "../../../core/shared/hooks";
import { Label } from "../../../core/label/Label";
import { List, Row, RowChevron, RowValue } from "../../../core/row/Row";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { Cell } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import { Stage, Viewport } from "../story/Viewport";
import { stillStates } from "../story/stillStates";

// This page puts the caption under the drawing (`.cap-under` after it).
function Captioned({
  caption,
  children,
}: {
  caption: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-[0px] flex-col gap-[10px]">
      {children}
      <span className="text-[11px] leading-[14px] [font-weight:500] text-text-2">
        {caption}
      </span>
    </div>
  );
}
import { SaveBar, SaveDock, saveRoom } from "./SaveBar";

const meta: Meta<typeof SaveBar> = {
  title: "Composed/Save bar",
  component: SaveBar,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof SaveBar>;

type SettingLine = {
  title: string;
  description?: string;
  on: boolean;
  changed?: boolean;
};

const wideLines: SettingLine[] = [
  {
    title: "Listen for the wake word",
    description: "Juno answers to “Hey Juno”.",
    on: true,
  },
  {
    title: "Show timers on the idle screen",
    description: "Under the clock.",
    on: true,
    changed: true,
  },
  {
    title: "Dim the screen at night",
    description: "From 22:00 to 07:00.",
    on: true,
    changed: true,
  },
  {
    title: "Read notifications aloud",
    description: "Only when you are in the room.",
    on: false,
  },
  {
    title: "Keep the screen on while charging",
    description: "Only on this tablet.",
    on: true,
  },
  { title: "Show the weather", description: "Next to the clock.", on: false },
];

const narrowLines: SettingLine[] = [
  { title: "Wake word", on: true },
  { title: "Idle timers", on: true, changed: true },
  { title: "Night dimming", on: true, changed: true },
  { title: "Quiet hours", on: false },
  { title: "Weather", on: true },
  { title: "Charging screen", on: false },
  { title: "Night light", on: true },
  { title: "Timers aloud", on: false },
  { title: "Clock style", on: true },
];

function Settings({ lines }: { lines: SettingLine[] }) {
  return (
    <Surface>
      {lines.map((line) => (
        <Setting
          key={line.title}
          title={line.title}
          description={line.description}
          changed={line.changed}
        >
          <Toggle aria-label={line.title} defaultChecked={line.on} />
        </Setting>
      ))}
    </Surface>
  );
}

// A stand-in for the tab bar of its own component: this page only.
function TabStandIn() {
  const tab = (name: string, glyph: ReactNode, on?: boolean) => (
    <div
      className={cx(
        "type-caption flex min-w-[0] flex-1 flex-col items-center gap-[3px] rounded-md pt-[6px] pb-[5px] tracking-[-.01em]!",
        on ? "bg-accent-soft text-accent-text" : "text-text-2",
      )}
    >
      {glyph}
      {name}
    </div>
  );
  return (
    <Glass
      thick
      className="absolute right-2 bottom-[10px] left-2 z-[5] flex items-stretch p-[5px] rounded-xl!"
    >
      {tab("Home", <Icon icon={House} />, true)}
      {tab("Alerts", <Icon icon={Bell} />)}
      {tab("Talk", <Icon icon={ChatCircle} />)}
      {tab("Lists", <Icon icon={ListChecks} />)}
      <span className="mx-[3px] my-[6px] w-px flex-none bg-line" />
      {tab("All", <Icon icon={SquaresFour} />)}
    </Glass>
  );
}

type SliceProps = {
  narrow?: boolean;
  /** The whole width of the page, the column still 520 wide. */
  full?: boolean;
  /** The shorter narrow slice of the saving page. */
  short?: boolean;
  lines: SettingLine[];
  shift?: number;
  tabs?: boolean;
  /** The bar shown, with room kept for it under the content. */
  bar?: { changeCount: number; saving?: boolean; className?: string };
};

// A slice of a screen: settings that scroll under the bar.
function Slice({
  narrow,
  full,
  short,
  lines,
  shift = 0,
  tabs,
  bar,
}: SliceProps) {
  const style = {
    marginTop: shift,
    ...(tabs ? { "--save-tabs": "72px" } : {}),
  } as CSSProperties;
  return (
    <Viewport
      width={narrow ? 300 : full ? "100%" : 520}
      height={narrow ? (short ? 270 : 420) : full ? 300 : 250}
    >
      <div
        className={cx("px-3 pt-3", full && "max-w-[520px]", bar && saveRoom)}
        style={style}
      >
        <Settings lines={lines} />
      </div>
      {tabs ? <TabStandIn /> : null}
      {bar ? (
        <SaveDock aboveTabs={tabs} tabsHeight={tabs ? 72 : undefined}>
          <SaveBar
            changeCount={bar.changeCount}
            saving={bar.saving}
            className={bar.className}
          />
        </SaveDock>
      ) : null}
    </Viewport>
  );
}

function Bars({ children }: { children: ReactNode }) {
  return <div className="flex flex-col items-start gap-4">{children}</div>;
}

function Kinds() {
  return (
    <Bars>
      <Cell caption="One change">
        <SaveBar changeCount={1} />
      </Cell>
      <Cell caption="Several">
        <SaveBar changeCount={3} />
      </Cell>
      <Cell caption="Many: the count only grows in width">
        <SaveBar changeCount={12} />
      </Cell>
    </Bars>
  );
}

function Hidden() {
  return (
    <div className="flex flex-col gap-4">
      <Captioned caption="Wide, no changes: no bar, no room kept for it">
        <Slice lines={wideLines} />
      </Captioned>
      <Captioned caption="Narrow, no changes: the tab bar alone">
        <Slice narrow lines={narrowLines} shift={-30} tabs />
      </Captioned>
    </div>
  );
}

function OnAWidePage() {
  return (
    <Captioned caption="Admin panel, desktop settings and tablet settings">
      <Slice lines={wideLines} shift={-30} bar={{ changeCount: 2 }} />
    </Captioned>
  );
}

function OnANarrowScreen() {
  return (
    <Captioned caption="The app on a phone. The tab bar: this page only">
      <Slice
        narrow
        lines={narrowLines}
        shift={-30}
        tabs
        bar={{ changeCount: 2 }}
      />
    </Captioned>
  );
}

function Saving() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Bars>
          <Cell caption="Saving">
            <SaveBar changeCount={2} saving />
          </Cell>
        </Bars>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Saving on a narrow page with no tab bar">
          <Slice
            narrow
            short
            lines={narrowLines}
            shift={-20}
            bar={{ changeCount: 2, saving: true }}
          />
        </Captioned>
      </Stage>
    </div>
  );
}

const pressedAndFocused = [
  ["Discard, hover", "discard-hover"],
  ["Discard, pressed", "discard-pressed"],
  ["Discard, focus", "discard-focus"],
  ["Save, pressed", "save-pressed"],
  ["Save, focus", "save-focus"],
] as const;

function PressedAndFocused() {
  return (
    <Bars>
      {pressedAndFocused.map(([caption, state]) => (
        <Cell key={state} caption={caption}>
          <div data-state={state}>
            <SaveBar changeCount={2} />
          </div>
        </Cell>
      ))}
    </Bars>
  );
}

function WhileHomeCannotBeReached() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Bars>
          <Cell caption="Before Save, the bar says where the changes will be kept">
            <SaveBar changeCount={2} offline />
          </Cell>
        </Bars>
      </Stage>
      <Stage ground="plain">
        <Setting
          title="Listen for the wake word"
          description="Juno answers to “Hey Juno”."
        >
          <Toggle aria-label="Listen for the wake word" defaultChecked />
        </Setting>
        <Setting
          title="Show timers on the idle screen"
          description={
            <span className="flex items-center gap-1">
              <Icon icon={CloudSlash} small />
              Waiting to send
            </span>
          }
        >
          <Toggle aria-label="Show timers on the idle screen" defaultChecked />
        </Setting>
        <span className="type-label px-pad text-text-2">
          The bar has gone. The dot is replaced by the mark until the change is
          sent
        </span>
      </Stage>
    </div>
  );
}

function WhereTheDotSits() {
  const withDot = (title: string) => (
    <span className="flex items-center gap-2">
      {title}
      <Dot kind="accent" />
    </span>
  );
  return (
    <Stage ground="plain" className="gap-2">
      <Label>Display</Label>
      <List>
        <Row
          title={withDot("Chat text size")}
          end={<RowValue>Large</RowValue>}
        />
        <Row title="Language" end={<RowValue>English</RowValue>} />
        <Row
          title={withDot("Night dimming")}
          onClick={() => undefined}
          end={
            <>
              <RowValue>On</RowValue>
              <RowChevron />
            </>
          }
        />
      </List>
      <span className="type-label px-pad text-text-2">
        The heading has no dot; the changed row has it after its title, and so
        does the row that leads to a page with a change inside
      </span>
    </Stage>
  );
}

function Density() {
  const slice = (
    <Slice lines={wideLines} shift={-30} bar={{ changeCount: 2 }} />
  );
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="Roomy">{slice}</Captioned>
      </Stage>
      <Stage ground="bare" className="compact">
        <Captioned caption="Compact">{slice}</Captioned>
      </Stage>
    </div>
  );
}

function WithoutBlur() {
  return (
    <div className="flex flex-col gap-6">
      <Stage ground="bare">
        <Captioned caption="No blur">
          <Slice
            lines={wideLines}
            shift={-30}
            bar={{
              changeCount: 2,
              className: "backdrop-filter-none! bg-glass-flat!",
            }}
          />
        </Captioned>
      </Stage>
      <Stage ground="bare">
        <Captioned caption="Solid, with a hairline">
          <Slice
            lines={wideLines}
            shift={-30}
            bar={{
              changeCount: 2,
              className: "backdrop-filter-none! border-line! bg-glass-solid!",
            }}
          />
        </Captioned>
      </Stage>
    </div>
  );
}

const pseudo = {
  hover: ['[data-state="discard-hover"] button:first-of-type'],
  active: [
    '[data-state="discard-pressed"] button:first-of-type',
    '[data-state="save-pressed"] button:last-of-type',
  ],
  focusVisible: [
    '[data-state="discard-focus"] button:first-of-type',
    '[data-state="save-focus"] button:last-of-type',
  ],
};

const sections: { name: string; body: ReactNode; own?: boolean }[] = [
  { name: "Kinds", body: <Kinds /> },
  { name: "Hidden", body: <Hidden /> },
  { name: "On a wide settings page", body: <OnAWidePage /> },
  { name: "On a narrow screen", body: <OnANarrowScreen /> },
  { name: "Saving", body: <Saving />, own: true },
  { name: "Pressed and focused", body: <PressedAndFocused /> },
  {
    name: "While home cannot be reached",
    body: <WhileHomeCannotBeReached />,
    own: true,
  },
  {
    name: "Where the dot sits on a row with a value and on a heading",
    body: <WhereTheDotSits />,
    own: true,
  },
  { name: "Roomy and compact", body: <Density />, own: true },
  {
    name: "Where glass cannot be blurred",
    body: <WithoutBlur />,
    own: true,
  },
];

function story(name: string): Story {
  const section = sections.find((one) => one.name === name);
  if (!section) throw new Error(name);
  return {
    name,
    parameters: { pseudo },
    render: () =>
      section.own ? (
        <div>{section.body}</div>
      ) : (
        <Stage ground="bare">{section.body}</Stage>
      ),
  };
}

export const WholePage: Story = {
  name: "Whole page",
  parameters: { pseudo },
  render: () => (
    <div className="flex w-[880px] max-w-full flex-col gap-6">
      {sections.map((section) => (
        <section key={section.name} className="flex flex-col gap-2">
          <h2 className="type-body-strong">{section.name}</h2>
          {section.own ? (
            section.body
          ) : (
            <Stage ground="bare">{section.body}</Stage>
          )}
        </section>
      ))}
    </div>
  ),
};

export const KindsStory = story("Kinds");
export const HiddenStory = story("Hidden");
export const OnAWideSettingsPage = story("On a wide settings page");
export const OnANarrowScreenStory = story("On a narrow screen");
export const SavingStory = story("Saving");
export const PressedAndFocusedStory = story("Pressed and focused");
export const WhileHomeCannotBeReachedStory = story(
  "While home cannot be reached",
);
export const WhereTheDotSitsStory = story(
  "Where the dot sits on a row with a value and on a heading",
);
export const RoomyAndCompact = story("Roomy and compact");
export const WhereGlassCannotBeBlurred = story("Where glass cannot be blurred");
