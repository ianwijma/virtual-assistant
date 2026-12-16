import type { Meta, StoryObj } from "@storybook/react-vite";
import { OnGlass } from "../../../core/story/stories";
import { ApprovalView } from "./ApprovalView";

const meta: Meta<typeof ApprovalView> = {
  title: "Tools/Approval View",
  component: ApprovalView,
};
export default meta;
type Story = StoryObj<typeof ApprovalView>;

const short = {
  description: "Send a notification to a person.",
  toolName: "notifications.send",
  rows: [
    { label: "To", value: "Sam" },
    {
      label: "Text",
      value: "Dinner is at 7. Can you bring the bread and the blue bowl?",
    },
    { label: "When", value: "Now" },
  ],
};

/** Design A: the description, one row per value, the tool's name, the buttons. */
export const LabelAndValueRows: Story = {
  render: () => (
    <OnGlass>
      <div className="w-[400px]">
        <ApprovalView {...short} />
      </div>
    </OnGlass>
  ),
};

/** A long value is cut after four lines, with "Show more". */
export const LongText: Story = {
  render: () => (
    <OnGlass>
      <div className="w-[400px]">
        <ApprovalView
          {...short}
          rows={[
            { label: "To", value: "Sam" },
            {
              label: "Text",
              value:
                "Dinner is at 7. Can you bring the bread and the blue bowl? " +
                "Grandma is coming too, so we need the big table from the shed. " +
                "Could you also pick up flowers on the way, and a bottle of " +
                "sparkling water? The door code is the usual one. Park behind " +
                "the house, the street is closed for the market.",
            },
            { label: "Items", value: "Bread\nBlue bowl" },
          ]}
        />
      </div>
    </OnGlass>
  ),
};
