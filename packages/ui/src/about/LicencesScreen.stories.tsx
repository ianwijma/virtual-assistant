import type { Meta, StoryObj } from "@storybook/react-vite";
import { Viewport } from "../composed/frames/story/Viewport";
import { LicencesScreen } from "./LicencesScreen";
import { type LicenceList, licenceListSchema } from "./licences";
import fixture from "./licences.fixture.json";

const licenceList: LicenceList = licenceListSchema.parse(fixture);

const meta: Meta<typeof LicencesScreen> = {
  title: "About/LicencesScreen",
  component: LicencesScreen,
  args: { licenceList },
};
export default meta;
type Story = StoryObj<typeof LicencesScreen>;

// A phone and a desktop window, each with the height of its place.
const phone = { width: 390, height: 760 };
const desktop = { width: 960, height: 640 };

function On({
  size,
  ...props
}: {
  size: { width: number; height: number };
} & Parameters<typeof LicencesScreen>[0]) {
  return (
    <Viewport width={size.width} height={size.height} className="p-3">
      <LicencesScreen {...props} className="h-full" />
    </Viewport>
  );
}

export const PhoneList: Story = {
  render: (args) => <On size={phone} {...args} />,
};

export const PhoneOpened: Story = {
  args: { initialOpenEntry: 0 },
  render: (args) => <On size={phone} {...args} />,
};

export const DesktopList: Story = {
  render: (args) => <On size={desktop} {...args} />,
};

export const DesktopOpened: Story = {
  args: { initialOpenEntry: 1 },
  render: (args) => <On size={desktop} {...args} />,
};

/** A development build: the file was not generated. */
export const NotInThisBuild: Story = {
  args: { licenceList: null },
  render: (args) => <On size={phone} {...args} />,
};
