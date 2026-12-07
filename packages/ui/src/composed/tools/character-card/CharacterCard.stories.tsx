import { Bell, CaretDown, X } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { type CSSProperties, type ReactNode, useEffect, useRef } from "react";
import { Button } from "../../../core/button/Button";
import { Chip } from "../../../core/chip/Chip";
import { Field } from "../../../core/field/Field";
import { Label } from "../../../core/label/Label";
import { List, Row } from "../../../core/row/Row";
import { Segmented } from "../../../core/segmented/Segmented";
import {
  Cell,
  Cells,
  OnBackdrop,
  Wallpaper,
} from "../../../core/story/stories";
import { Backdrop, Glass, Scrim, Surface } from "../../../core/surface/Surface";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { CharacterCard, CharacterCardRow } from "./CharacterCard";

const meta: Meta<typeof CharacterCard> = {
  title: "Tools/Character Card",
  component: CharacterCard,
};
export default meta;
type Story = StoryObj<typeof CharacterCard>;

// Stand-in for the assistant's whole figure, which the figure view draws. Its
// size is the CSS variable --size, set by the card. The colours are the
// person's accent: a figure has no colours of its own.
function StandInFigure({ oneColour }: { oneColour?: boolean }) {
  const head: CSSProperties = {
    width: "var(--size)",
    height: "var(--size)",
    borderRadius: "42% 42% 46% 46% / 48% 48% 44% 44%",
    background: `linear-gradient(160deg, ${oneColour ? "var(--accent)" : "var(--accent-2)"}, var(--accent))`,
    boxShadow:
      "0 0 calc(var(--size) * .4) -6px var(--accent), inset 0 calc(var(--size) * -.08) calc(var(--size) * .16) rgba(0,0,0,.18)",
  };
  return (
    <span className="inline-flex flex-none flex-col items-center">
      <span className="relative z-[1] block flex-none" style={head}>
        <span className="absolute top-[40%] left-[30%] h-[16%] w-[10%] rounded-full bg-[#fff]" />
        <span className="absolute top-[40%] right-[30%] h-[16%] w-[10%] rounded-full bg-[#fff]" />
      </span>
      <span
        className="block"
        style={{
          width: "calc(var(--size) * .78)",
          height: "calc(var(--size) * .9)",
          marginTop: "calc(var(--size) * -.08)",
          borderRadius: "40% 40% 28% 28% / 34% 34% 20% 20%",
          background:
            "linear-gradient(180deg, var(--accent), color-mix(in srgb, var(--accent) 70%, var(--bg)))",
        }}
      />
    </span>
  );
}

// The small figure of the closed card row: 20, compact 16.
function SmallFigure({ oneColour }: { oneColour?: boolean }) {
  return (
    <span className="my-[1px] flex [--size:20px] [.compact_&]:[--size:16px] [&_span]:shadow-none!">
      <StandInFigure oneColour={oneColour} />
    </span>
  );
}

const juno = (
  <CharacterCard
    figure={<StandInFigure />}
    name="Juno"
    wakePhrase="Hey Juno"
    kind="household"
  />
);

export const TwoColoursAndOne: Story = {
  name: "Two colours and one",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Two colours">{juno}</Cell>
      <Cell caption="Two colours, warm">
        <CharacterCard
          figure={<StandInFigure />}
          name="Basil"
          wakePhrase="Hey Basil"
          kind="household"
        />
      </Cell>
      <Cell caption="One colour">
        <CharacterCard
          figure={<StandInFigure oneColour />}
          name="Pip"
          wakePhrase="Hey Pip"
          kind="household"
        />
      </Cell>
    </OnBackdrop>
  ),
};

export const HouseholdAndPersonal: Story = {
  name: "Household and personal",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Household">{juno}</Cell>
      <Cell caption="Personal">
        <CharacterCard
          figure={<StandInFigure />}
          name="Mika"
          wakePhrase="Hey Mika"
          kind="personal"
        />
      </Cell>
    </OnBackdrop>
  ),
};

export const ALongName: Story = {
  name: "A long name",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Long name and long phrase">
        <CharacterCard
          figure={<StandInFigure />}
          name="Juno, the helper for the whole family and every guest who visits"
          wakePhrase="Hey Juno, are you there, I need some help"
          kind="household"
        />
      </Cell>
      <Cell caption="Short">
        <CharacterCard
          figure={<StandInFigure />}
          name="Jo"
          wakePhrase="Hey Jo"
          kind="household"
        />
      </Cell>
    </OnBackdrop>
  ),
};

export const WhatTheCardShowsNow: Story = {
  name: "What the card shows now",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Idle">{juno}</Cell>
      <Cell caption="Talking now on a device">
        <CharacterCard
          figure={<StandInFigure />}
          name="Juno"
          wakePhrase="Hey Juno"
          kind="household"
          talkingOn="Kitchen tablet"
        />
      </Cell>
    </OnBackdrop>
  ),
};

// Stand-in for the settings of an assistant: the groups come from the
// settings group part, which another thread builds.
function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1">
      <Label>{title}</Label>
      <Surface className="flex flex-col gap-3 p-3">{children}</Surface>
    </section>
  );
}

function SettingsStandIn({ withHead }: { withHead?: boolean }) {
  return (
    <div className="flex flex-col gap-5">
      {withHead ? (
        <div className="flex flex-col gap-1">
          <span className="type-label text-text-2">Assistants / Juno</span>
          <h2 className="type-title m-[0]">Juno</h2>
          <p className="type-body m-[0] text-text-2">
            Its voice, its wake word and what it may do.
          </p>
        </div>
      ) : null}
      <Group title="Name">
        <Field label="Name" defaultValue="Juno" />
        <Field label="Wake phrase" defaultValue="Hey Juno" />
      </Group>
      <Group title="Voice">
        <Field label="Voice" defaultValue="Warm, calm" icon={<CaretDown />} />
        <Field label="Language" defaultValue="English" icon={<CaretDown />} />
      </Group>
      <Group title="Who it talks to">
        <Segmented
          block
          defaultValue="household"
          options={[
            { value: "household", label: "Household" },
            { value: "person", label: "One person" },
          ]}
        />
        <Setting title="Answers guests" description="Without a name or a list.">
          <Toggle defaultChecked aria-label="Answers guests" />
        </Setting>
      </Group>
      <Group title="Brain">
        <Field
          label="AI provider"
          defaultValue="Local model (small)"
          icon={<CaretDown />}
        />
      </Group>
      <Group title="Abilities">
        <Setting
          title="Lists and reminders"
          description="Shopping, errands, alarms."
        >
          <Toggle defaultChecked aria-label="Lists and reminders" />
        </Setting>
        <Setting title="Timers" description="Counts down and rings.">
          <Toggle defaultChecked aria-label="Timers" />
        </Setting>
        <Setting title="Clipboard" description="Searches what was copied.">
          <Toggle aria-label="Clipboard" />
        </Setting>
      </Group>
    </div>
  );
}

// The page scrolls and the card stays, 16 from the top.
function BesidePage({
  scrolled,
  withHead,
}: {
  scrolled: number;
  withHead?: boolean;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (box.current) box.current.scrollTop = scrolled;
  }, [scrolled]);
  return (
    <div
      ref={box}
      className="box-border flex h-[440px] w-full items-start gap-4 overflow-auto rounded-lg border border-line border-solid p-3 [scrollbar-width:none]"
    >
      <div className="min-w-[0] flex-1">
        <SettingsStandIn withHead={withHead} />
      </div>
      <CharacterCard
        sticky
        figure={<StandInFigure />}
        name="Juno"
        wakePhrase="Hey Juno"
        kind="household"
      />
    </div>
  );
}

export const BesideTheSettings: Story = {
  name: "Beside the settings",
  render: () => (
    <Surface className="flex flex-col gap-4 p-4">
      <Cell caption="At the top of the page">
        <BesidePage scrolled={0} withHead />
      </Cell>
      <Cell caption="Scrolled down: the card has stayed">
        <BesidePage scrolled={260} />
      </Cell>
    </Surface>
  ),
};

export const AboveTheSettingsOnANarrowPage: Story = {
  name: "Above the settings on a narrow page",
  render: () => (
    <Surface className="p-4">
      <Cells align="top">
        <Cell caption="Across the page" width={340}>
          <div className="flex w-full flex-col gap-4">
            <CharacterCard
              form="across"
              figure={<StandInFigure />}
              name="Juno"
              wakePhrase="Hey Juno"
              kind="household"
            />
            <Group title="Name">
              <Field label="Name" defaultValue="Juno" />
              <Field label="Wake phrase" defaultValue="Hey Juno" />
            </Group>
          </div>
        </Cell>
        <Cell caption="Across, long name" width={340}>
          <CharacterCard
            form="across"
            figure={<StandInFigure />}
            name="Juno, the helper for the whole family"
            wakePhrase="Hey Juno, are you there"
            kind="personal"
          />
        </Cell>
        <Cell caption="Talking now" width={340}>
          <CharacterCard
            form="across"
            figure={<StandInFigure />}
            name="Juno"
            wakePhrase="Hey Juno"
            kind="household"
            talkingOn="Kitchen tablet"
          />
        </Cell>
      </Cells>
    </Surface>
  ),
};

// Stand-in for a slice of a screen with a sheet over it.
function SheetOver({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="relative h-[460px] w-[340px] max-w-full flex-none overflow-hidden rounded-lg border border-line border-solid">
      <div className="absolute inset-x-3 top-3">
        <List kind="float">
          <Row
            float
            fresh={false}
            className="bg-[color-mix(in_srgb,var(--accent)_10%,var(--glass))]"
            leading={<SmallFigure />}
            title="Juno"
            description="Say “Hey Juno”"
            end={<Chip>Household</Chip>}
            onClick={() => {}}
          />
          <Row
            float
            onClick={() => {}}
            leading={<Bell />}
            title="Dinner is at 19:00"
            description="Juno"
            end={<Chip>Now</Chip>}
          />
        </List>
      </div>
      <Scrim className="absolute inset-[0px] backdrop-blur-[3px]" />
      <div className="absolute inset-[0px] flex items-center justify-center p-3">
        <Glass thick className="relative flex w-full flex-col gap-3 p-4">
          <Button
            kind="quiet"
            size="small"
            iconOnly
            aria-label="Close"
            className="absolute top-2 right-2 z-[1]"
          >
            <X />
          </Button>
          {children}
        </Glass>
      </div>
    </Backdrop>
  );
}

export const ClosedAndOpenedAsACard: Story = {
  name: "Closed and opened, as a card",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Closed: a row">
        <div className="w-[360px]">
          <List kind="float">
            <Row
              float
              onClick={() => {}}
              leading={<SmallFigure />}
              title="Juno"
              description="Say “Hey Juno”"
              end={<Chip>Household</Chip>}
            />
            <Row
              float
              onClick={() => {}}
              leading={<SmallFigure oneColour />}
              title="Mika"
              description="Say “Hey Mika”"
              end={<Chip>Personal</Chip>}
            />
            <Row
              float
              onClick={() => {}}
              leading={<SmallFigure />}
              title="Basil"
              description="Talking now on Kitchen tablet"
              end={<Chip>Household</Chip>}
            />
          </List>
        </div>
      </Cell>
      <Cell caption="Opened: the sheet">
        <SheetOver>
          <CharacterCard
            form="in-sheet"
            figure={<StandInFigure />}
            name="Juno"
            wakePhrase="Hey Juno"
            kind="household"
            talkingOn="Kitchen tablet"
          />
        </SheetOver>
      </Cell>
    </OnBackdrop>
  ),
};

export const SeveralCharactersInARow: Story = {
  name: "Several characters in a row",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <CharacterCardRow>
        {juno}
        <CharacterCard
          figure={<StandInFigure />}
          name="Mika"
          wakePhrase="Hey Mika"
          kind="personal"
        />
        <CharacterCard
          figure={<StandInFigure oneColour />}
          name="Pip"
          wakePhrase="Hey Pip"
          kind="household"
          talkingOn="Kitchen tablet"
        />
      </CharacterCardRow>
    </Backdrop>
  ),
};

export const OnAWallpaperAndOnOurBackdrop: Story = {
  name: "On a wallpaper and on our backdrop",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnBackdrop align="top">
        <Cell caption="Our backdrop">{juno}</Cell>
      </OnBackdrop>
      <Wallpaper className="rounded-xl p-6">
        <Cells align="top">
          <Cell caption="On a wallpaper">{juno}</Cell>
          <Cell caption="On a wallpaper, one colour">
            <CharacterCard
              figure={<StandInFigure oneColour />}
              name="Pip"
              wakePhrase="Hey Pip"
              kind="personal"
            />
          </Cell>
        </Cells>
      </Wallpaper>
    </div>
  ),
};

export const WhereGlassCannotBlur: Story = {
  name: "Where glass cannot blur",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="No blur">
        <CharacterCard
          fallback="no-blur"
          figure={<StandInFigure />}
          name="Juno"
          wakePhrase="Hey Juno"
          kind="household"
        />
      </Cell>
      <Cell caption="No blur, talking">
        <CharacterCard
          fallback="no-blur"
          figure={<StandInFigure />}
          name="Juno"
          wakePhrase="Hey Juno"
          kind="personal"
          talkingOn="Kitchen tablet"
        />
      </Cell>
    </OnBackdrop>
  ),
};

// The page shows roomy and compact; here the toolbar's density does.
export const RoomyAndCompact: Story = {
  name: "Roomy and compact",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Beside the settings">
        <CharacterCard
          figure={<StandInFigure />}
          name="Juno"
          wakePhrase="Hey Juno"
          kind="household"
          talkingOn="Kitchen tablet"
        />
      </Cell>
      <Cell caption="Across" width={340}>
        <CharacterCard
          form="across"
          figure={<StandInFigure />}
          name="Juno"
          wakePhrase="Hey Juno"
          kind="household"
        />
      </Cell>
    </OnBackdrop>
  ),
};
