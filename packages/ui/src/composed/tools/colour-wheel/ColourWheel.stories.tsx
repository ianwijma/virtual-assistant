import {
  CaretLeft,
  ChatCircle,
  ClockCounterClockwise,
  House,
  Robot,
  SquaresFour,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ReactNode, useState } from "react";
import { Dot } from "../../../core/badge/Badge";
import { Button } from "../../../core/button/Button";
import { Label, Path } from "../../../core/label/Label";
import { cx } from "../../../core/shared/hooks";
import { Cell, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import {
  DevicePreview,
  DevicePreviewOne,
} from "../device-preview/DevicePreview";
import { ColourRing, ColourWheel, type ColourWheelProps } from "./ColourWheel";
import { mainColour, secondColour } from "./colour-wheel";

const meta: Meta<typeof ColourWheel> = {
  title: "Tools/Colour Wheel",
  component: ColourWheel,
};
export default meta;
type Story = StoryObj<typeof ColourWheel>;

// The wheel with its own state, as a page would hold it.
function Wheel({
  mainHue: firstMain = 5,
  secondHue: firstSecond = 75,
  oneColour: firstOne = false,
  onOneColourChange,
  ...props
}: Partial<ColourWheelProps>) {
  const [mainHue, setMainHue] = useState(firstMain);
  const [secondHue, setSecondHue] = useState(firstSecond);
  const [oneColour, setOneColour] = useState(firstOne);
  return (
    <ColourWheel
      {...props}
      mainHue={mainHue}
      onMainHueChange={setMainHue}
      secondHue={secondHue}
      onSecondHueChange={setSecondHue}
      oneColour={oneColour}
      onOneColourChange={onOneColourChange ? setOneColour : undefined}
    />
  );
}

// A plain box, as the pages hold the wheel in.
function PlainBox({
  width,
  children,
}: {
  width?: number;
  children: ReactNode;
}) {
  return (
    <Surface
      className="flex w-full flex-col gap-3 p-4"
      style={width === undefined ? undefined : { width }}
    >
      {children}
    </Surface>
  );
}

export const TheWheel: Story = {
  name: "The wheel",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Narrow: the wells go under the ring" width={330}>
        <PlainBox>
          <Wheel hint readable />
        </PlainBox>
      </Cell>
      <Cell caption="Wide: the wells beside the ring" width={520}>
        <PlainBox width={520}>
          <Wheel hint readable />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const AHandleInUse: Story = {
  name: "A handle in use",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Main handle in focus" width={300}>
        <PlainBox>
          <Wheel focusedHandle="main" />
        </PlainBox>
      </Cell>
      <Cell caption="Second handle in focus" width={300}>
        <PlainBox>
          <Wheel focusedHandle="second" />
        </PlainBox>
      </Cell>
      <Cell caption="Second handle dragged" width={300}>
        <PlainBox>
          <Wheel secondHue={40} draggedHandle="second" />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const CloseTogetherTheSameHardToRead: Story = {
  name: "Close together, the same, hard to read",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Close together" width={300}>
        <PlainBox>
          <Wheel mainHue={20} secondHue={30} readable />
        </PlainBox>
      </Cell>
      <Cell caption="Reduced to one colour" width={300}>
        <PlainBox>
          <Wheel oneColour readable />
        </PlainBox>
      </Cell>
      <Cell caption="Hard to read" width={300}>
        <PlainBox>
          <Wheel mainHue={105} secondHue={85} readable={false} />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

// Stand-in for the page's slice of a screen: a frame on the page ground.
function Slice({
  width,
  height,
  children,
}: {
  width: number;
  height: number;
  children: ReactNode;
}) {
  return (
    <div
      className="relative max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid bg-bg"
      style={{ width, height }}
    >
      {children}
    </div>
  );
}

// Stand-in for the page head and the settings group, which are other threads' parts.
function WidePage({
  title,
  path,
  subtitle,
  groupLabel,
  groupNote,
  children,
}: {
  title: string;
  path: string[];
  subtitle: string;
  groupLabel: string;
  groupNote: string;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-4 px-4 pt-4">
      <div className="flex flex-col gap-1">
        <Path parts={path} />
        <h2 className="type-title m-[0]">{title}</h2>
        <p className="type-label m-[0] text-text-2">{subtitle}</p>
      </div>
      <section className="flex flex-col gap-2">
        <div>
          <Label kind="section" className="px-[0]!">
            {groupLabel}
          </Label>
          <p className="type-label m-[0] text-text-2">{groupNote}</p>
        </div>
        <Surface className="p-4">{children}</Surface>
      </section>
    </div>
  );
}

// Stand-in for the page's save bar: the one primary action of the screen.
function SaveBar({ count, className }: { count: string; className?: string }) {
  return (
    <Glass
      className={cx("flex items-center gap-3 px-4 py-2", className)}
      role="status"
    >
      <span className="type-label flex flex-1 items-center gap-2 text-text-2">
        <Dot kind="accent" />
        {count}
      </span>
      <Button kind="quiet" size="small">
        Discard
      </Button>
      <Button kind="primary" size="small">
        Save
      </Button>
    </Glass>
  );
}

// Stand-in for the phone's tab bar.
function TabBar() {
  const tabs = [
    { name: "Overview", icon: <House /> },
    { name: "Juno", icon: <Robot /> },
    { name: "Timeline", icon: <ClockCounterClockwise /> },
    { name: "Chat", icon: <ChatCircle /> },
    { name: "All", icon: <SquaresFour /> },
  ];
  return (
    <Glass
      thick
      className="absolute right-2 bottom-2 left-2 flex justify-around px-2 py-2"
    >
      {tabs.map((tab) => (
        <span
          key={tab.name}
          className="type-caption flex flex-col items-center gap-1 text-text-2"
        >
          {tab.icon}
          {tab.name}
        </span>
      ))}
    </Glass>
  );
}

const previewWords = "A quick preview. The change is kept when you save.";

// The wheel with the preview in the colours it makes: under it, or beside it.
function WheelWithPreview({ wide }: { wide: boolean }) {
  const [mainHue, setMainHue] = useState(5);
  const [secondHue, setSecondHue] = useState(75);
  const colors: [string, string] = [
    mainColour(mainHue),
    secondColour(secondHue),
  ];
  return (
    <div
      className={cx(
        "flex flex-col gap-4",
        wide && "flex-row items-start gap-8",
      )}
    >
      <div className={cx(wide && "min-w-[0] flex-1")}>
        <ColourWheel
          mainHue={mainHue}
          onMainHueChange={setMainHue}
          secondHue={secondHue}
          onSecondHueChange={setSecondHue}
          hint
          readable
        >
          {wide ? null : (
            <Label kind="field" className="self-start">
              Your own accent
              <Dot kind="accent" pop label="changed" />
            </Label>
          )}
        </ColourWheel>
      </div>
      <div className="flex min-w-[0] flex-col gap-2">
        <span className="type-label text-text-2">
          {wide ? "Preview, on all four devices" : "Preview"}
        </span>
        {wide ? (
          <DevicePreview
            devices={["phone", "tablet", "desktop", "admin"]}
            colors={colors}
          />
        ) : (
          <DevicePreviewOne device="phone" title="This phone" colors={colors}>
            {previewWords}
          </DevicePreviewOne>
        )}
      </div>
    </div>
  );
}

export const InTheAccentPickerNarrow: Story = {
  name: "In the accent picker, narrow",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Narrow, with the save bar">
        <Slice width={360} height={920}>
          <Glass className="absolute top-2 right-2 left-2 flex items-center gap-2 px-3 py-2">
            <span className="type-label flex items-center gap-1 text-text-2">
              <CaretLeft />
              Accent
            </span>
            <span className="type-body-strong flex-1 text-center">
              Your own
            </span>
          </Glass>
          <div className="px-4 pt-[64px]">
            <PlainBox>
              <WheelWithPreview wide={false} />
            </PlainBox>
          </div>
          <SaveBar
            count="1 change"
            className="absolute right-2 bottom-[88px] left-2"
          />
          <TabBar />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const InTheAccentPickerWide: Story = {
  name: "In the accent picker, wide",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Wide, with the save bar">
        <Slice width={900} height={740}>
          <WidePage
            title="Your own accent"
            path={["Appearance", "Your own accent"]}
            subtitle="Two colours made by hand. A device or a person can use them too."
            groupLabel="Household accent"
            groupNote="Used on every device unless a device or a person sets their own."
          >
            <WheelWithPreview wide />
          </WidePage>
          <SaveBar
            count="2 changes"
            className="absolute right-4 bottom-4 left-4"
          />
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Compact" width={330}>
        <PlainBox>
          <Wheel hint readable />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

// The bare ring on a hue pair, with the colours its wells would make.
function BareRing({ size }: { size: "roomy" | "compact" }) {
  const [mainHue, setMainHue] = useState(5);
  const [secondHue, setSecondHue] = useState(75);
  return (
    <ColourRing
      size={size}
      mainHue={mainHue}
      onMainHueChange={setMainHue}
      secondHue={secondHue}
      onSecondHueChange={setSecondHue}
    />
  );
}

export const OneSizeOfRing: Story = {
  name: "One size of ring",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="176, roomy" width={208}>
        <BareRing size="roomy" />
      </Cell>
      <Cell caption="136, compact" width={168}>
        <BareRing size="compact" />
      </Cell>
    </OnBackdrop>
  ),
};

export const HowToMakeOneColour: Story = {
  name: "How to make one colour",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Toggle off" width={300}>
        <PlainBox>
          <Wheel onOneColourChange={() => {}} />
        </PlainBox>
      </Cell>
      <Cell caption="Toggle on" width={300}>
        <PlainBox>
          <Wheel oneColour onOneColourChange={() => {}} />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};
