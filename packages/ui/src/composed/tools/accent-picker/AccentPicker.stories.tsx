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
import { Cell, Cells, OnBackdrop } from "../../../core/story/stories";
import { Glass, Surface } from "../../../core/surface/Surface";
import {
  AccentPicker,
  AccentPickerActions,
  type AccentPickerProps,
} from "./AccentPicker";
import type { AccentColours } from "./accent-picker";

const meta: Meta<typeof AccentPicker> = {
  title: "Tools/Accent Picker",
  component: AccentPicker,
};
export default meta;
type Story = StoryObj<typeof AccentPicker>;

const pinkAndAmber: AccentColours = [
  "light-dark(oklch(.58 .19 5),oklch(.76 .15 5))",
  "light-dark(oklch(.80 .14 75),oklch(.78 .13 75))",
];
const yellowish: AccentColours = [
  "light-dark(oklch(.58 .19 105),oklch(.76 .15 105))",
  "light-dark(oklch(.80 .14 100),oklch(.78 .13 100))",
];

// The picker with its own state, as a page would hold it.
function Picker(props: Partial<AccentPickerProps>) {
  const [value, setValue] = useState(
    props.value ?? { kind: "accent" as const, accent: "ember" },
  );
  const [following, setFollowing] = useState(props.following ?? false);
  return (
    <AccentPicker
      label="Accent"
      {...props}
      value={value}
      onValueChange={setValue}
      following={following}
      onFollowingChange={setFollowing}
    />
  );
}

// A plain box, as the pages hold the picker in.
function PlainBox({ children }: { children: ReactNode }) {
  return (
    <Surface className="flex w-full flex-col gap-3 p-4">{children}</Surface>
  );
}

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

export const ThePickerNarrow: Story = {
  name: "The picker, narrow",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A built-in accent chosen, in a plain box" width={360}>
        <PlainBox>
          <Picker />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const ThePickerWideOnAnAdminPage: Story = {
  name: "The picker, wide, on an admin page",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Household accent, wide, with the four devices">
        <Slice width={900} height={650}>
          <WidePage
            title="Appearance"
            path={["Appearance"]}
            subtitle="How every device looks, unless a device or a person has chosen their own."
            groupLabel="Accent"
            groupNote="Used on every device unless a device or a person sets their own."
          >
            <Picker
              label="Household accent"
              previewLabel="Preview, on all four devices"
              previewDevices={["phone", "tablet", "desktop", "admin"]}
            />
          </WidePage>
        </Slice>
      </Cell>
    </OnBackdrop>
  ),
};

export const BuiltInAccentsOnly: Story = {
  name: "Built-in accents only",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="For the household or a device" width={360}>
        <PlainBox>
          <Picker builtInOnly />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const WhatIsChosen: Story = {
  name: "What is chosen",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="A built-in accent: Aurora" width={310}>
        <PlainBox>
          <Picker value={{ kind: "accent", accent: "aurora" }} />
        </PlainBox>
      </Cell>
      <Cell caption="A pair from the grid" width={310}>
        <PlainBox>
          <Picker value={{ kind: "pair", colors: ["#8E3B9E", "#FF9E7A"] }} />
        </PlainBox>
      </Cell>
      <Cell caption="Your own colour" width={360}>
        <PlainBox>
          <Picker
            value={{ kind: "own", colors: pinkAndAmber }}
            ownColors={pinkAndAmber}
          />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const FollowsTheHouseholdAndHardToRead: Story = {
  name: "Follows the household, and hard to read",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Follows the household (Tide)" width={310}>
        <PlainBox>
          <Picker
            label="Accent of this device"
            household={{ kind: "accent", accent: "tide" }}
            following
            value={{ kind: "accent", accent: "ember" }}
          />
        </PlainBox>
      </Cell>
      <Cell caption="Its own (Ember)" width={310}>
        <PlainBox>
          <Picker
            label="Accent of this device"
            household={{ kind: "accent", accent: "tide" }}
            value={{ kind: "accent", accent: "ember" }}
          />
        </PlainBox>
      </Cell>
      <Cell caption="Hard to read" width={360}>
        <PlainBox>
          <Picker
            readable={false}
            value={{ kind: "own", colors: yellowish }}
            ownColors={yellowish}
          />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

// Stand-in for the page's save bar: the one primary action of the screen.
function SaveBar({ className }: { className?: string }) {
  return (
    <Glass
      className={cx("flex items-center gap-3 px-4 py-2", className)}
      role="status"
    >
      <span className="type-label flex flex-1 items-center gap-2 text-text-2">
        <Dot kind="accent" />1 change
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

export const ChangedWithTheSaveBar: Story = {
  name: "Changed, with the save bar",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Narrow">
        <Slice width={360} height={740}>
          <Glass className="absolute top-2 right-2 left-2 flex items-center gap-2 px-3 py-2">
            <span className="type-label flex items-center gap-1 text-text-2">
              <CaretLeft />
              Appearance
            </span>
            <span className="type-body-strong flex-1 text-center">Accent</span>
          </Glass>
          <div className="px-4 pt-[64px]">
            <PlainBox>
              <Picker
                changed
                value={{ kind: "pair", colors: ["#E0457B", "#F2A93B"] }}
              />
            </PlainBox>
          </div>
          <SaveBar className="absolute right-2 bottom-[88px] left-2" />
          <TabBar />
        </Slice>
      </Cell>
      <Cell caption="Wide">
        <Slice width={900} height={780}>
          <WidePage
            title="Appearance"
            path={["Appearance"]}
            subtitle="How every device looks, unless a device or a person has chosen their own."
            groupLabel="Accent"
            groupNote="Used on every device unless a device or a person sets their own."
          >
            <Picker
              changed
              label="Household accent"
              value={{ kind: "pair", colors: ["#E0457B", "#F2A93B"] }}
              previewLabel="Preview, on all four devices"
              previewDevices={["phone", "tablet", "desktop", "admin"]}
            />
          </WidePage>
          <SaveBar className="absolute right-4 bottom-4 left-4" />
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
          <Picker value={{ kind: "accent", accent: "moss" }} />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const WithoutBlur: Story = {
  name: "Without blur",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur" width={360}>
        <PlainBox>
          <Picker
            previewFallback="no-blur"
            value={{ kind: "accent", accent: "blossom" }}
          />
        </PlainBox>
      </Cell>
    </OnBackdrop>
  ),
};

export const TheWordsOfTheLink: Story = {
  name: "The words of the link",
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        <Cell caption="Make your own" width={340}>
          <AccentPickerActions className="w-[340px]" />
        </Cell>
      </Cells>
    </OnBackdrop>
  ),
};
