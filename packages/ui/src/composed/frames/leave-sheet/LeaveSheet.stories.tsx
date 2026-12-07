import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Label } from "../../../core/label/Label";
import { List, Row, RowValue } from "../../../core/row/Row";
import { Surface } from "../../../core/surface/Surface";
import { Captioned, Stage, Viewport } from "../story/Viewport";
import { stillStates } from "../story/stillStates";
import { LeaveSheet, LeaveSheetLayer } from "./LeaveSheet";

const meta: Meta<typeof LeaveSheet> = {
  title: "Composed/Leave sheet",
  component: LeaveSheet,
  decorators: [stillStates],
};
export default meta;
type Story = StoryObj<typeof LeaveSheet>;

// The page behind the sheet: a label and two settings.
function Behind() {
  return (
    <div className="absolute inset-x-3 top-3 flex flex-col gap-2">
      <Label>Wake word</Label>
      <Surface>
        <List>
          <Row title="Wake word" end={<RowValue>Hey Juno</RowValue>} />
          <Row title="Night dimming" end={<RowValue>On</RowValue>} />
        </List>
      </Surface>
    </div>
  );
}

function Screens({
  wide,
  narrow,
}: {
  wide: readonly string[];
  narrow: readonly string[];
}) {
  return (
    <div className="flex flex-col gap-4">
      <Captioned caption={wide.length > 1 ? "Wide, two changes" : "Wide"}>
        <Viewport width="100%" height={340}>
          <Behind />
          <LeaveSheetLayer still changes={wide} />
        </Viewport>
      </Captioned>
      <Captioned
        caption={narrow.length > 1 ? "Narrow, four changes" : "Narrow"}
      >
        <Viewport width={300} height={360}>
          <Behind />
          <LeaveSheetLayer still changes={narrow} />
        </Viewport>
      </Captioned>
    </div>
  );
}

const wake = ["Wake word"];
const two = ["Wake word", "Night dimming"];
const four = ["Wake word", "Night dimming", "Quiet hours", "Weather"];

const sections: { name: string; body: ReactNode; own?: boolean }[] = [
  { name: "One change", body: <Screens wide={wake} narrow={wake} /> },
  { name: "Several changes", body: <Screens wide={two} narrow={four} /> },
  {
    name: "Sheet alone, and compact",
    own: true,
    body: (
      <div className="flex flex-col gap-6">
        <Stage ground="bare">
          <LeaveSheet changes={two} />
        </Stage>
        <Stage ground="bare" className="compact">
          <LeaveSheet changes={two} />
        </Stage>
      </div>
    ),
  },
];

function story(name: string): Story {
  const section = sections.find((one) => one.name === name);
  if (!section) throw new Error(name);
  return {
    name,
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

export const OneChange = story("One change");
export const SeveralChanges = story("Several changes");
export const SheetAloneAndCompact = story("Sheet alone, and compact");
