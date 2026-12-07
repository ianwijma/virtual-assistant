import type { Meta, StoryObj } from "@storybook/react-vite";
import { Cell, Cells, OnBackdrop } from "../../../core/story/stories";
import { Swatch } from "../../../core/swatch/Swatch";
import {
  type DeviceKind,
  DevicePreview,
  DevicePreviewOne,
} from "./DevicePreview";

const meta: Meta<typeof DevicePreview> = {
  title: "Tools/Device Preview",
  component: DevicePreview,
};
export default meta;
type Story = StoryObj<typeof DevicePreview>;

export const AllFourInARow: Story = {
  name: "All four in a row",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Ember, all four">
        <DevicePreview accent="ember" />
      </Cell>
    </OnBackdrop>
  ),
};

const words = "A quick preview. The change is kept when you save.";
const singles: [DeviceKind, string, string][] = [
  ["phone", "This phone", "On a phone"],
  ["tablet", "This tablet", "On a tablet"],
  ["desktop", "This desktop", "On the desktop"],
  ["admin", "The admin panel", "For the admin panel"],
];

export const OneDevice: Story = {
  name: "One device",
  render: () => (
    <OnBackdrop align="top">
      {singles.map(([device, title, caption]) => (
        <Cell key={device} caption={caption}>
          <DevicePreviewOne device={device} title={title} accent="ember">
            {words}
          </DevicePreviewOne>
        </Cell>
      ))}
    </OnBackdrop>
  ),
};

export const LightAndDark: Story = {
  name: "Light and dark",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="Light">
        <DevicePreview accent="aurora" mode="light" />
      </Cell>
      <Cell caption="Dark">
        <DevicePreview accent="aurora" mode="dark" />
      </Cell>
    </OnBackdrop>
  ),
};

function Accents({ names }: { names: string[] }) {
  return (
    <OnBackdrop>
      <div className="flex flex-col gap-4">
        {names.map((name) => (
          <div key={name} className={`accent-${name}`}>
            <span className="mb-2 flex items-center gap-2">
              <Swatch size="small" accent={name} aria-label={name} />
              <b className="type-label [font-weight:600]">
                {name[0]?.toUpperCase() + name.slice(1)}
              </b>
            </span>
            <DevicePreview accent={name} />
          </div>
        ))}
      </div>
    </OnBackdrop>
  );
}

export const TheSevenAccents1Of2: Story = {
  name: "The seven accents, 1 of 2",
  render: () => <Accents names={["tide", "ember", "aurora", "moss"]} />,
};

export const TheSevenAccents2Of2: Story = {
  name: "The seven accents, 2 of 2",
  render: () => <Accents names={["blossom", "cherry", "graphite"]} />,
};

export const APairOfOnesOwn: Story = {
  name: "A pair of one's own",
  render: () => (
    <OnBackdrop>
      <div className="flex flex-col gap-4">
        <Cell caption="Your own: pink and amber">
          <DevicePreview
            colors={[
              "light-dark(oklch(.58 .19 5),oklch(.76 .15 5))",
              "light-dark(oklch(.80 .14 75),oklch(.78 .13 75))",
            ]}
          />
        </Cell>
        <Cell caption="A pair: teal and gold">
          <DevicePreview colors={["#0F7B8A", "#F2C14E"]} />
        </Cell>
      </div>
    </OnBackdrop>
  ),
};

export const NarrowTheRowWraps: Story = {
  name: "Narrow: the row wraps",
  render: () => (
    <OnBackdrop align="top">
      <Cell caption="300 wide" width={300}>
        <DevicePreview accent="blossom" className="w-[300px]" />
      </Cell>
    </OnBackdrop>
  ),
};

export const OneSizeForTheDrawings: Story = {
  name: "One size for the drawings",
  render: () => (
    <OnBackdrop>
      <Cells align="top">
        <Cell caption="72 × 128 and 128 × 92">
          <DevicePreview accent="ember" devices={["phone", "tablet"]} />
        </Cell>
      </Cells>
    </OnBackdrop>
  ),
};
