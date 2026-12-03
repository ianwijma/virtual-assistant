import { Globe, Lock } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { OnGlass, OnPlain } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass } from "../surface/Surface";
import { Field, MessageField } from "./Field";

const meta: Meta<typeof Field> = {
  title: "Core/Text field",
  // The id follows the page's file name.
  id: "core-field",
  component: Field,
};
export default meta;
type Story = StoryObj<typeof Field>;

// The pointer states are stills. `data-state` sits on the input; the frame
// round it, or the button beside it, carries the state.
const stills = {
  pseudo: {
    hover: [
      'div:has(> input[data-state="hover"])',
      'input[data-state="copy-hover"] ~ button',
    ],
    active: [
      'input[data-state="copy-active"] ~ button',
      'input[data-state="send-active"] ~ button',
    ],
    focusVisible: ['input[data-state="copy-focus"] ~ button'],
    focusWithin: [
      'div:has(> input[data-state="focus"])',
      'div:has(> textarea[data-state="focus"])',
    ],
  },
};

function Cell({
  width,
  caption,
  children,
}: {
  width: number;
  caption: string;
  children: ReactNode;
}) {
  return (
    <figure className="m-[0] flex flex-col gap-[6px]" style={{ width }}>
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

function Cells({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-start gap-x-4 gap-y-[14px]">
      {children}
    </div>
  );
}

const bins = "Bins go out on Thursday.\nSam has the spare key.";
const fiveLines =
  "Bins go out on Thursday.\nSam has the spare key.\nJo is away until Monday.\nKit needs a lift at four.\nAsk Alex about the boiler.";

export const Parts: Story = {
  render: () => (
    <OnGlass>
      <Cell width={260} caption="Label, value and hint">
        <Field
          label="Device name"
          defaultValue="Kitchen tablet"
          hint="Shown in the list of devices."
        />
      </Cell>
    </OnGlass>
  ),
};

export const States: Story = {
  parameters: stills,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <div className="flex flex-col gap-[14px]">
          <Cells>
            <Cell width={140} caption="Rest">
              <Field label="Name" defaultValue="Alex" />
            </Cell>
            <Cell width={140} caption="Pointed at">
              <Field label="Name" defaultValue="Alex" data-state="hover" />
            </Cell>
            <Cell width={140} caption="Focus">
              <Field label="Name" defaultValue="Alex" data-state="focus" />
            </Cell>
            <Cell width={140} caption="Changed">
              <Field label="Name" defaultValue="Alexander" changed />
            </Cell>
          </Cells>
          <Cells>
            <Cell width={140} caption="Error">
              <Field
                label="Wake word"
                defaultValue="Hey"
                message="Too short."
              />
            </Cell>
            <Cell width={140} caption="Disabled">
              <Field label="Name" defaultValue="Alex" disabled />
            </Cell>
            <Cell width={140} caption="Read-only value">
              <Field
                label="Home address"
                defaultValue="juno.home.local"
                readOnly
              />
            </Cell>
            <Cell width={140} caption="Changed, error, focus">
              <Field
                label="Wake word"
                defaultValue="Hey"
                changed
                message="Too short."
                data-state="focus"
              />
            </Cell>
          </Cells>
        </div>
      </OnGlass>
      <OnPlain>
        <Cells>
          <Cell width={140} caption="Rest">
            <Field label="Name" defaultValue="Alex" />
          </Cell>
          <Cell width={140} caption="Focus">
            <Field label="Name" defaultValue="Alex" data-state="focus" />
          </Cell>
          <Cell width={140} caption="Changed">
            <Field label="Name" defaultValue="Alexander" changed />
          </Cell>
          <Cell width={140} caption="Error">
            <Field label="Wake word" defaultValue="Hey" message="Too short." />
          </Cell>
          <Cell width={140} caption="Disabled">
            <Field label="Name" defaultValue="Alex" disabled />
          </Cell>
        </Cells>
      </OnPlain>
    </div>
  ),
};

function Address({
  caption,
  state,
  copied,
  copyable = true,
}: {
  caption: string;
  state?: "copy-hover" | "copy-active" | "copy-focus";
  copied?: boolean;
  copyable?: boolean;
}) {
  return (
    <Cell width={215} caption={caption}>
      <Field
        label="Home address"
        defaultValue="juno.home.local"
        readOnly
        copyable={copyable}
        copied={copied}
        data-state={state}
      />
    </Cell>
  );
}

export const ReadOnlyValue: Story = {
  name: "A read-only value",
  parameters: stills,
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <div className="flex flex-col gap-[14px]">
          <Cells>
            <Address caption="No copy button" copyable={false} />
            <Address caption="With copy, at rest" />
            <Address caption="Copy, pointed at" state="copy-hover" />
            <Address caption="Copy, pressed" state="copy-active" />
          </Cells>
          <Cells>
            <Address caption="Copy, focus" state="copy-focus" />
            <Address caption="Copied: the icon is a tick for a moment" copied />
            <Cell width={215} caption="A code with copy">
              <Field
                label="Device code"
                defaultValue="K7M2-9QX4"
                readOnly
                copyable
              />
            </Cell>
            <Cell width={215} caption="A value with no copy">
              <Field label="Owner" defaultValue="Alex" readOnly />
            </Cell>
          </Cells>
        </div>
      </OnGlass>
      <div className="compact">
        <OnPlain>
          <Cells>
            <Address caption="No copy button" copyable={false} />
            <Address caption="With copy" />
            <Address caption="Copied" copied />
          </Cells>
        </OnPlain>
      </div>
    </div>
  ),
};

export const IconButtonUnit: Story = {
  name: "With an icon, a button, a unit",
  parameters: stills,
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-[14px]">
        <Cells>
          <Cell width={215} caption="Icon before">
            <Field label="Wi-Fi network" defaultValue="Home" icon={<Globe />} />
          </Cell>
          <Cell width={215} caption="Clear at the end">
            <Field label="Message" defaultValue="Back at six" clearable />
          </Cell>
          <Cell width={215} caption="Password">
            <Field
              label="Password"
              type="password"
              defaultValue="sunny-kettle-42"
              icon={<Lock />}
            />
          </Cell>
          <Cell width={215} caption="Password, shown">
            <Field
              label="Password"
              type="password"
              defaultValue="sunny-kettle-42"
              icon={<Lock />}
              data-state="focus"
              data-reveal=""
            />
          </Cell>
        </Cells>
        <Cells>
          <Cell width={100} caption="Number with a unit">
            <Field label="Quiet after" defaultValue="5" unit="min" />
          </Cell>
          <Cell width={100} caption="Number in focus">
            <Field
              label="Volume"
              defaultValue="70"
              unit="%"
              changed
              data-state="focus"
            />
          </Cell>
          <Cell width={215} caption="Multi-line, two lines">
            <Field
              label="Note"
              multiline
              defaultValue={bins}
              hint="Shown on the kitchen tablet."
            />
          </Cell>
          <Cell width={215} caption="The same field, five lines: taller">
            <Field
              label="Note"
              multiline
              defaultValue={fiveLines}
              hint="Shown on the kitchen tablet."
            />
          </Cell>
          <Cell width={215} caption="Multi-line, empty">
            <Field
              label="Note"
              multiline
              placeholder="Write a note"
              data-state="focus"
            />
          </Cell>
        </Cells>
      </div>
    </OnGlass>
  ),
  // "Password, shown" is the password after a press on Show.
  play: ({ canvasElement }) => {
    canvasElement
      .querySelector<HTMLButtonElement>(
        "input[data-reveal] ~ button[aria-label='Show password']",
      )
      ?.click();
  },
};

function Bar({ children }: { children: ReactNode }) {
  return <Glass className="w-full rounded-full p-1">{children}</Glass>;
}

export const MessageFieldOnGlass: Story = {
  name: "The message field of the chat bar",
  parameters: stills,
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <Cells>
        <Cell width={215} caption="Empty, send dimmed">
          <Bar>
            <MessageField placeholder="Type to Juno…" />
          </Bar>
        </Cell>
        <Cell width={215} caption="Focus">
          <Bar>
            <MessageField placeholder="Type to Juno…" data-state="focus" />
          </Bar>
        </Cell>
        <Cell width={215} caption="Typed, send ready">
          <Bar>
            <MessageField
              placeholder="Type to Juno…"
              defaultValue="Add milk to the list"
              data-state="focus"
            />
          </Bar>
        </Cell>
        <Cell width={215} caption="Send pressed">
          <Bar>
            <MessageField
              placeholder="Type to Juno…"
              defaultValue="Add milk to the list"
              data-state="send-active"
            />
          </Bar>
        </Cell>
      </Cells>
    </Backdrop>
  ),
};

function SizeCells() {
  return (
    <Cells>
      <Cell width={215} caption="Regular">
        <Field label="Name" defaultValue="Alex" />
      </Cell>
      <Cell width={215} caption="Small">
        <Field label="Name" defaultValue="Alex" size="small" />
      </Cell>
    </Cells>
  );
}

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className="flex flex-col gap-4">
      <OnGlass>
        <SizeCells />
      </OnGlass>
      <div className="compact">
        <OnGlass>
          <SizeCells />
        </OnGlass>
      </div>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <div className="compact">
      <OnPlain>
        <div className="grid max-w-[640px] grid-cols-2 gap-4">
          <Field label="Device name" defaultValue="Kitchen tablet" />
          <Field label="Wake word" defaultValue="Hey Juno" changed />
          <Field label="Home address" defaultValue="juno.home.local" readOnly />
          <Field label="Quiet after" defaultValue="5" unit="min" />
          <Field label="Timer name" message="Give the timer a name." />
          <Field
            label="Owner"
            defaultValue="Alex"
            disabled
            hint="Only an admin can change this."
          />
        </div>
      </OnPlain>
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-3">
        <Field label="Name" defaultValue="Alex" changed />
        <Field label="Wake word" defaultValue="Hey" message="Too short." />
        <Field
          label="Home address"
          defaultValue="juno.home.local"
          readOnly
          copyable
        />
        <Field label="Quiet after" defaultValue="5" unit="min" size="small" />
        <Field label="Note" multiline defaultValue={bins} />
        <Field label="Owner" defaultValue="Alex" disabled />
        <MessageField placeholder="Type to Juno…" defaultValue="Add milk" />
      </div>
    </StoryGrid>
  ),
};
