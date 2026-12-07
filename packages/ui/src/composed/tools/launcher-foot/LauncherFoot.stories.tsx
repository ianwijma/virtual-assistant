import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Chip } from "../../../core/chip/Chip";
import { Cell, Cells, Wallpaper } from "../../../core/story/stories";
import { Glass } from "../../../core/surface/Surface";
import { type FootPerson, LauncherFoot } from "./LauncherFoot";
import { type FootHint, hintsOfView } from "./launcher-foot";

const meta: Meta<typeof LauncherFoot> = {
  title: "Tools/Launcher Foot",
  component: LauncherFoot,
};
export default meta;
type Story = StoryObj<typeof LauncherFoot>;

const alex: FootPerson = {
  name: "Alex",
  initial: "A",
  accentClass: "accent-tide",
};

const enter = "↵";
const more: FootHint = { keys: ["Ctrl", "K"], label: "More" };

// The hints of an area: Enter, Ctrl K, Esc, with the words of that area.
function area(main: string, escWord: string): FootHint[] {
  return [{ keys: enter, label: main }, more, { keys: "Esc", label: escWord }];
}

const openClose = area("Open", "Close");

const noop = () => {};

// The page's bare ground: the desktop wallpaper under the window.
function OnDesktop({ children }: { children: ReactNode }) {
  return (
    <Wallpaper className="rounded-xl p-6">
      <Cells align="top">{children}</Cells>
    </Wallpaper>
  );
}

// A stand-in window of thick glass, as the page draws it (this page only).
function Win({
  width,
  height,
  fallback,
  children,
}: {
  width: number;
  height?: number;
  fallback?: "no-blur" | "solid";
  children: ReactNode;
}) {
  return (
    <Glass
      thick
      fallback={fallback}
      className="relative flex max-w-full flex-none flex-col overflow-hidden rounded-xl"
      style={{ width, height }}
    >
      {children}
    </Glass>
  );
}

type FootCellProps = {
  caption: string;
  hints: FootHint[];
  width?: number;
  waitingCount?: number;
  fallback?: "no-blur" | "solid";
  state?: "hover" | "active" | "focus";
  name?: string;
};

// One window with only the foot in it.
function FootCell({
  caption,
  hints,
  width = 440,
  waitingCount,
  fallback,
  state,
  name = alex.name,
}: FootCellProps) {
  return (
    <Cell caption={caption}>
      <Win width={width} fallback={fallback}>
        <LauncherFoot
          person={{ ...alex, name }}
          hints={hints}
          waitingCount={waitingCount}
          onOpenAccount={noop}
          data-state={state}
        />
      </Win>
    </Cell>
  );
}

export const TheFoot: Story = {
  name: "The foot",
  render: () => (
    <OnDesktop>
      <FootCell caption="The actions view" hints={openClose} />
    </OnDesktop>
  ),
};

export const TheHintsOfEachView: Story = {
  name: "The hints of each view",
  render: () => (
    <OnDesktop>
      <FootCell
        caption="Actions, before typing"
        hints={area("Open", "Close")}
      />
      <FootCell
        caption="Actions, typing: Esc clears"
        hints={area("Run", "Clear")}
      />
      <FootCell
        caption="Clipboard: Enter copies"
        hints={area("Copy", "Close")}
      />
      <FootCell
        caption="Notifications: Enter opens to read"
        hints={area("Open", "Close")}
      />
      <FootCell
        caption="A row's panel, closed again"
        hints={area("Open", "Back")}
      />
    </OnDesktop>
  ),
};

export const HintsInTheSettingsAndInTalking: Story = {
  name: "Hints in the settings and in talking",
  render: () => (
    <OnDesktop>
      <FootCell caption="Settings, the list" hints={hintsOfView("settings")} />
      <FootCell
        caption="Settings, a search typed"
        hints={hintsOfView("settings", true)}
      />
      <FootCell caption="Talking" hints={hintsOfView("talking")} />
    </OnDesktop>
  ),
};

export const ThePerson: Story = {
  name: "The person",
  parameters: {
    pseudo: {
      hover: ['[data-state="hover"] button'],
      active: ['[data-state="active"] button'],
      focusVisible: ['[data-state="focus"] button'],
    },
  },
  render: () => (
    <OnDesktop>
      <FootCell caption="Rest" hints={openClose} />
      <FootCell caption="Pointed at" hints={openClose} state="hover" />
      <FootCell caption="Pressed" hints={openClose} state="active" />
      <FootCell caption="Focus" hints={openClose} state="focus" />
      <FootCell
        caption="A long name is cut"
        hints={openClose}
        name="Alexandra van der Westhuizen-Smith"
      />
    </OnDesktop>
  ),
};

// Stand-ins for the head and the results, which have their own components.
function HeadStandIn({ text }: { text: string }) {
  return (
    <div className="flex flex-col gap-3 p-pad">
      <span className="type-body text-text-2">{text}</span>
      <div className="flex gap-2">
        <Chip>Clipboard</Chip>
        <Chip>Timers</Chip>
        <Chip>Lists</Chip>
        <Chip>Notifications</Chip>
      </div>
    </div>
  );
}

function ResultsStandIn({ height }: { height?: number }) {
  return (
    <div
      className="flex flex-1 flex-col gap-2 p-pad type-label text-text-2"
      style={{ minHeight: height }}
    >
      <span>Results (stand-in)</span>
    </div>
  );
}

function BannerStandIn() {
  return (
    <div className="mx-pad mb-2 rounded-md bg-control px-3 py-2 type-label text-warning">
      Home cannot be reached. Copy from 14:02.
    </div>
  );
}

export const ChangesWaitingWhileHomeCannotBeReached: Story = {
  name: "Changes waiting, while home cannot be reached",
  render: () => (
    <OnDesktop>
      <Cell caption="After the name, in the foot">
        <Win width={440}>
          <HeadStandIn text="Search commands, views and clipboard" />
          <BannerStandIn />
          <div className="min-h-[0] flex-1" />
          <LauncherFoot
            person={alex}
            hints={openClose}
            waitingCount={3}
            onOpenAccount={noop}
          />
        </Win>
      </Cell>
    </OnDesktop>
  ),
};

export const LongHints: Story = {
  name: "Long hints",
  render: () => (
    <OnDesktop>
      <FootCell caption="Room for all three" hints={openClose} width={440} />
      <FootCell caption="Esc drops" hints={openClose} width={340} />
      <FootCell caption="Ctrl K drops too" hints={openClose} width={260} />
      <FootCell
        caption="A long main action"
        hints={area("Copy as plain text", "Close")}
        width={300}
      />
    </OnDesktop>
  ),
};

function Together({
  caption,
  width,
  height,
  search,
  hints,
  waitingCount,
}: {
  caption: string;
  width: number;
  height?: number;
  search: string;
  hints: FootHint[];
  waitingCount?: number;
}) {
  return (
    <Cell caption={caption}>
      <Win width={width} height={height}>
        <HeadStandIn text={search} />
        {waitingCount ? <BannerStandIn /> : null}
        <ResultsStandIn />
        <LauncherFoot
          person={alex}
          hints={hints}
          waitingCount={waitingCount}
          onOpenAccount={noop}
        />
      </Win>
    </Cell>
  );
}

export const TheThreePartsTogetherInTheWindow: Story = {
  name: "The three parts together in the window",
  render: () => (
    <OnDesktop>
      <Together
        caption="Before typing, 440 wide"
        width={440}
        search="Search commands, views and clipboard"
        hints={area("Open", "Close")}
      />
      <Together
        caption="Typed results, 440 wide"
        width={440}
        search="tim"
        hints={area("Run", "Clear")}
      />
      <Together
        caption="The clipboard area, 540 wide, with a stand-in preview"
        width={540}
        height={330}
        search="Search the clipboard"
        hints={area("Copy", "Close")}
      />
      <Together
        caption="Home out of reach, 440 wide"
        width={440}
        search="Search commands, views and clipboard"
        hints={area("Open", "Close")}
        waitingCount={3}
      />
      <Together
        caption="Roomy, for reference, 540 wide"
        width={540}
        search="tim"
        hints={area("Run", "Clear")}
      />
    </OnDesktop>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnDesktop>
      <FootCell
        caption="No blur"
        hints={openClose}
        waitingCount={3}
        fallback="no-blur"
      />
    </OnDesktop>
  ),
};
