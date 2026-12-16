import type { Meta, StoryObj } from "@storybook/react-vite";
import { OnGlass } from "../../../core/story/stories";
import {
  type ApprovalValue,
  type ApprovalValueRow,
  ApprovalView,
} from "./ApprovalView";

const meta: Meta<typeof ApprovalView> = {
  title: "Tools/Approval View",
  component: ApprovalView,
};
export default meta;
type Story = StoryObj<typeof ApprovalView>;

const text = (value_text: string): ApprovalValue => ({
  value_kind: "text",
  value_text,
});
const word = (value_text: string): ApprovalValue => ({
  value_kind: "placeholder",
  value_text,
});
const row = (label: string, ...values: ApprovalValue[]): ApprovalValueRow => ({
  label,
  label_is_exact_name: false,
  values,
});

const short = {
  assistantName: "Juno",
  description: "Send a notification to a person.",
  toolName: "notifications.send",
  rows: [
    row("To", text("Sam")),
    row(
      "Text",
      text("Dinner is at 7. Can you bring the bread and the blue bowl?"),
    ),
    row("When", text("Now")),
  ],
};

/** Design A: who asks, the description, one row per value, the tool's name, the buttons. */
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
            row("To", text("Sam")),
            row(
              "Text",
              text(
                "Dinner is at 7. Can you bring the bread and the blue bowl? " +
                  "Grandma is coming too, so we need the big table from the shed. " +
                  "Could you also pick up flowers on the way, and a bottle of " +
                  "sparkling water? The door code is the usual one. Park behind " +
                  "the house, the street is closed for the market.",
              ),
            ),
            row("Items", text("Bread"), text("Blue bowl")),
          ]}
        />
      </div>
    </OnGlass>
  ),
};

/**
 * Values that could mislead: an empty value, the word "Empty" as text, a
 * text with a hidden character and its warning line, and two names that
 * read the same.
 */
export const MisleadingValues: Story = {
  render: () => (
    <OnGlass>
      <div className="w-[400px]">
        <ApprovalView
          assistantName="Juno"
          description="Search the clipboard history."
          toolName="clipboard.search"
          rows={[
            row("Query", word("Empty")),
            row("Label", text("Empty")),
            row("Tag", text("pay​roll")),
            {
              label: "person",
              label_is_exact_name: true,
              values: [text("Alex")],
            },
            {
              label: "Person",
              label_is_exact_name: true,
              values: [text("Sam")],
            },
            row("Urgent", word("No")),
          ]}
        />
      </div>
    </OnGlass>
  ),
};
