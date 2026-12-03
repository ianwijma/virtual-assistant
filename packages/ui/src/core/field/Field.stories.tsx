import { Globe, Lock } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { StoryGrid, StoryRow } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Field, MessageField } from "./Field";

// The page is `field`, the title of the page is "Text field": the story id
// must start with `core-field--`, so the title is "Core/Field".
const meta: Meta<typeof Field> = { title: "Core/Field", component: Field };
export default meta;
type Story = StoryObj<typeof Field>;

const caption = "type-caption text-text-2";

function Cell({
  width,
  caption: text,
  children,
}: {
  width: number;
  caption: string;
  children: React.ReactNode;
}) {
  return (
    <figure className="flex flex-col gap-2" style={{ width }}>
      {children}
      <figcaption className={caption}>{text}</figcaption>
    </figure>
  );
}

const bins = "Bins go out on Thursday.\nSam has the spare key.";
const fiveLines =
  "Bins go out on Thursday.\nSam has the spare key.\nJo is away until Monday.\nKit needs a lift at four.\nAsk Alex about the boiler.";

export const Parts: Story = {
  render: () => (
    <Cell width={260} caption="Label, value and hint">
      <Field
        label="Device name"
        defaultValue="Kitchen tablet"
        hint="Shown in the list of devices."
      />
    </Cell>
  ),
};

const stateCells = (
  <>
    <Cell width={140} caption="Rest">
      <Field label="Name" defaultValue="Alex" />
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
    <Cell width={140} caption="Read-only value">
      <Field label="Home address" defaultValue="juno.home.local" readOnly />
    </Cell>
    <Cell width={140} caption="Changed and error">
      <Field
        label="Wake word"
        defaultValue="Hey"
        changed
        message="Too short."
      />
    </Cell>
  </>
);

export const States: Story = {
  render: () => (
    <div className="flex flex-col gap-6">
      <Backdrop className="rounded-lg p-4">
        <StoryRow>{stateCells}</StoryRow>
      </Backdrop>
      <Surface className="p-4">
        <StoryRow>{stateCells}</StoryRow>
      </Surface>
    </div>
  ),
};

// Focus is a real state: the story takes the focus when it opens.
export const Focus: Story = {
  render: () => (
    <Cell width={140} caption="Focus">
      <Field label="Name" defaultValue="Alex" />
    </Cell>
  ),
  play: ({ canvasElement }) => {
    canvasElement.querySelector("input")?.focus();
  },
};

export const ReadOnlyValue: Story = {
  name: "A read-only value",
  render: () => (
    <div className="flex flex-col gap-6">
      <StoryRow>
        <Cell width={215} caption="No copy button">
          <Field label="Home address" defaultValue="juno.home.local" readOnly />
        </Cell>
        <Cell width={215} caption="With copy, at rest">
          <Field
            label="Home address"
            defaultValue="juno.home.local"
            readOnly
            copyable
          />
        </Cell>
        <Cell width={215} caption="Copied: the icon is a tick for a moment">
          <Field
            label="Home address"
            defaultValue="juno.home.local"
            readOnly
            copyable
            copied
          />
        </Cell>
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
      </StoryRow>
    </div>
  ),
};

export const IconButtonUnit: Story = {
  name: "With an icon, a button, a unit",
  render: () => (
    <div className="flex flex-col gap-6">
      <StoryRow>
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
      </StoryRow>
      <StoryRow>
        <Cell width={100} caption="Number with a unit">
          <Field label="Quiet after" defaultValue="5" unit="min" />
        </Cell>
        <Cell width={100} caption="Number, changed">
          <Field label="Volume" defaultValue="70" unit="%" changed />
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
          <Field label="Note" multiline placeholder="Write a note" />
        </Cell>
      </StoryRow>
    </div>
  ),
};

export const MessageFieldOnGlass: Story = {
  name: "The message field of the chat bar",
  render: () => (
    <Backdrop className="rounded-lg p-4">
      <StoryRow>
        <Cell width={260} caption="Empty, send dimmed">
          <Glass className="w-full rounded-full p-1">
            <MessageField placeholder="Type to Juno…" />
          </Glass>
        </Cell>
        <Cell width={260} caption="Typed, send ready">
          <Glass className="w-full rounded-full p-1">
            <MessageField
              placeholder="Type to Juno…"
              defaultValue="Add milk to the list"
            />
          </Glass>
        </Cell>
      </StoryRow>
    </Backdrop>
  ),
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <StoryRow>
      <Cell width={215} caption="Regular">
        <Field label="Name" defaultValue="Alex" />
      </Cell>
      <Cell width={215} caption="Small">
        <Field label="Name" defaultValue="Alex" size="small" />
      </Cell>
    </StoryRow>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Surface className="grid max-w-[640px] grid-cols-2 gap-4 p-4">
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
    </Surface>
  ),
};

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
