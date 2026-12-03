import { Gear } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Cells, OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass } from "../surface/Surface";
import {
  Bar,
  LevelBars,
  Loader,
  Steps,
  TimingStrip,
  WaitLine,
} from "./Progress";

const meta: Meta = { title: "Core/Progress" };
export default meta;
type Story = StoryObj;

const stack = "flex flex-col gap-[10px]";
const row = "flex min-w-[0] items-center gap-[10px]";

function Caption({ children }: { children: ReactNode }) {
  return <span className="type-caption text-text-2">{children}</span>;
}

/** A specimen with its name under it. */
function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-[0] flex flex-col items-start gap-[6px]">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

function TopBar() {
  return (
    <Glass className="flex min-h-control items-center rounded-lg px-4 py-2">
      <b className="type-body-strong grow">Lists</b>
      <Gear />
    </Glass>
  );
}

export const WaitingForTheServer: Story = {
  name: "Waiting for the server",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <div className={stack}>
        <TopBar />
        <WaitLine />
        <Caption>Moving. It appears after 500 ms.</Caption>
        <TopBar />
        <WaitLine still />
        <Caption>Standing still, for reduced motion</Caption>
      </div>
    </Backdrop>
  ),
};

export const LoaderRing: Story = {
  name: "Loader",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <Cells>
          <Cell caption="Regular">
            <Loader />
          </Cell>
          <Cell caption="Large">
            <Loader large />
          </Cell>
          <Cell caption="With a word">
            <span className={row}>
              <Loader />
              <span className="type-label text-text-2">Getting the lists</span>
            </span>
          </Cell>
        </Cells>
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Cells>
            <Cell caption="Regular">
              <Loader />
            </Cell>
            <Cell caption="Large">
              <Loader large />
            </Cell>
          </Cells>
        </OnPlain>
      </div>
    </div>
  ),
};

export const StepsOfASetUp: Story = {
  name: "Steps",
  render: () => (
    <OnGlass>
      <Cells>
        <Cell caption="First step">
          <Steps count={5} current={0} />
        </Cell>
        <Cell caption="Third step">
          <Steps count={5} current={2} />
        </Cell>
        <Cell caption="Last step">
          <Steps count={5} current={4} />
        </Cell>
      </Cells>
    </OnGlass>
  ),
};

function BarRow({
  label,
  shown,
  children,
}: {
  label: string;
  shown: string;
  children: ReactNode;
}) {
  return (
    <div className={row}>
      <span className="type-label w-[96px] shrink-0 text-text-2">{label}</span>
      {children}
      <span className="type-label whitespace-nowrap tabular-nums">{shown}</span>
    </div>
  );
}

export const BarAndLevel: Story = {
  name: "A bar with a known amount, and the level of a voice",
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-4">
        <div className={stack}>
          <BarRow label="Downloading" shown="38%">
            <Bar value={38} label="Downloading" />
          </BarRow>
          <BarRow label="Thin" shown="72%">
            <Bar value={72} thin label="Thin" />
          </BarRow>
          <BarRow label="A part of it" shown="20–50%">
            <Bar from={20} value={30} label="A part of it" />
          </BarRow>
        </div>
        <Cells>
          <Cell caption="Level at rest">
            <LevelBars />
          </Cell>
          <Cell caption="Level while speaking (moves)">
            <LevelBars speaking />
          </Cell>
        </Cells>
      </div>
    </OnGlass>
  ),
};

function Request({
  title,
  took,
  children,
}: {
  title: string;
  took: string;
  children: ReactNode;
}) {
  return (
    <div className={stack}>
      <div className={row}>
        <span className="type-body-strong grow">{title}</span>
        <span className="type-label tabular-nums text-text-2">{took}</span>
      </div>
      {children}
    </div>
  );
}

export const HowLongEachPartTook: Story = {
  name: "How long each part took",
  render: () => (
    <OnPlain>
      <div className={stack}>
        <Request title="Set a timer for pasta" took="1.4 s">
          <TimingStrip
            parts={[
              { time: 3 },
              { time: 5, tone: "middle" },
              { time: 12, tone: "slowest" },
              { time: 2, tone: "middle" },
            ]}
          />
        </Request>
        <Request title="Add milk to the shopping list" took="0.9 s">
          <TimingStrip
            parts={[
              { time: 2 },
              { time: 9, tone: "slowest" },
              { time: 3, tone: "middle" },
              { time: 2, tone: "middle" },
            ]}
          />
        </Request>
      </div>
    </OnPlain>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Glass className="flex flex-col gap-3 p-pad">
        <div className={row}>
          <Loader />
          <span className="type-body grow">Sending 3 changes</span>
          <span className="type-label text-text-2">Kitchen tablet</span>
        </div>
        <div className={row}>
          <b className="type-body-strong grow">Juno is speaking</b>
          <LevelBars speaking />
        </div>
        <div className="flex justify-center">
          <Steps count={5} current={1} />
        </div>
      </Glass>
    </Backdrop>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-4">
        <WaitLine still />
        <div className="flex items-center gap-4">
          <Loader />
          <Loader large />
          <Steps count={5} current={2} />
          <LevelBars speaking />
        </div>
        <Bar value={38} label="Downloading" />
        <Bar value={72} thin label="Thin" />
        <TimingStrip
          parts={[
            { time: 3 },
            { time: 5, tone: "middle" },
            { time: 12, tone: "slowest" },
          ]}
        />
      </div>
    </StoryGrid>
  ),
};
