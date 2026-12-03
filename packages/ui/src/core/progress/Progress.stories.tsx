import { Gear } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { StoryGrid, StoryRow } from "../story/StoryGrid";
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

const stack = "flex flex-col gap-4";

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
    <Backdrop className="rounded-lg p-6">
      <div className={stack}>
        <TopBar />
        <WaitLine />
        <span className="type-caption text-text-2">
          Moving. It appears after 500 ms.
        </span>
        <TopBar />
        <WaitLine still />
        <span className="type-caption text-text-2">
          Standing still, for reduced motion
        </span>
      </div>
    </Backdrop>
  ),
};

export const LoaderRing: Story = {
  name: "Loader",
  render: () => (
    <div className="flex flex-col gap-6">
      <StoryRow label="Regular, large, with a word">
        <Loader />
        <Loader large />
        <span className="flex items-center gap-2">
          <Loader />
          <span className="type-label text-text-2">Getting the lists</span>
        </span>
      </StoryRow>
    </div>
  ),
};

export const StepsOfASetUp: Story = {
  name: "Steps",
  render: () => (
    <StoryRow>
      <figure className={stack}>
        <Steps count={5} current={0} />
        <figcaption className="type-caption text-text-2">First step</figcaption>
      </figure>
      <figure className={stack}>
        <Steps count={5} current={2} />
        <figcaption className="type-caption text-text-2">Third step</figcaption>
      </figure>
      <figure className={stack}>
        <Steps count={5} current={4} />
        <figcaption className="type-caption text-text-2">Last step</figcaption>
      </figure>
    </StoryRow>
  ),
};

function BarRow({
  label,
  shown,
  children,
}: {
  label: string;
  shown: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex items-center gap-2">
      <span className="type-label w-24 shrink-0 text-text-2">{label}</span>
      {children}
      <span className="type-label whitespace-nowrap tabular-nums">{shown}</span>
    </div>
  );
}

export const BarAndLevel: Story = {
  name: "A bar with a known amount, and the level of a voice",
  render: () => (
    <div className="flex flex-col gap-6">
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
      <StoryRow>
        <figure className={stack}>
          <LevelBars />
          <figcaption className="type-caption text-text-2">
            Level at rest
          </figcaption>
        </figure>
        <figure className={stack}>
          <LevelBars speaking />
          <figcaption className="type-caption text-text-2">
            Level while speaking (moves)
          </figcaption>
        </figure>
      </StoryRow>
    </div>
  ),
};

export const HowLongEachPartTook: Story = {
  name: "How long each part took",
  render: () => (
    <div className="flex max-w-xl flex-col gap-4">
      <div className="flex flex-col gap-2">
        <div className="flex items-center">
          <span className="type-body-strong grow">Set a timer for pasta</span>
          <span className="type-label tabular-nums text-text-2">1.4 s</span>
        </div>
        <TimingStrip
          parts={[
            { time: 3 },
            { time: 5, tone: "middle" },
            { time: 12, tone: "slowest" },
            { time: 2, tone: "middle" },
          ]}
        />
      </div>
      <div className="flex flex-col gap-2">
        <div className="flex items-center">
          <span className="type-body-strong grow">
            Add milk to the shopping list
          </span>
          <span className="type-label tabular-nums text-text-2">0.9 s</span>
        </div>
        <TimingStrip
          parts={[
            { time: 2 },
            { time: 9, tone: "slowest" },
            { time: 3, tone: "middle" },
            { time: 2, tone: "middle" },
          ]}
        />
      </div>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-lg p-6">
      <Glass className="flex max-w-md flex-col gap-3 rounded-lg p-pad">
        <div className="flex items-center gap-2">
          <Loader />
          <span className="type-body grow">Sending 3 changes</span>
          <span className="type-label text-text-2">Kitchen tablet</span>
        </div>
        <div className="flex items-center gap-2">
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

export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className={stack}>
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
