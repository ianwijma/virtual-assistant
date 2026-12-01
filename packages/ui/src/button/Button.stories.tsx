import { HeemIconProvider, Plus } from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Button } from "./Button";

const meta: Meta<typeof Button> = { title: "Core/Button", component: Button };
export default meta;
type Story = StoryObj<typeof Button>;

const row = "flex flex-wrap items-center gap-4";

export const Kinds: Story = {
  render: () => (
    <div className={row}>
      <Button kind="primary">Save</Button>
      <Button>Snooze</Button>
      <Button kind="quiet">Cancel</Button>
      <Button kind="danger">Remove</Button>
      <Button kind="primary" icon={<Plus />}>
        Add
      </Button>
    </div>
  ),
};

export const Sizes: Story = {
  render: () => (
    <div className={row}>
      <Button size="small" kind="primary">
        Small
      </Button>
      <Button kind="primary">Regular</Button>
      <Button size="large" kind="primary">
        Large
      </Button>
    </div>
  ),
};

export const Disabled: Story = {
  render: () => (
    <div className={row}>
      <Button kind="primary" disabled>
        Save
      </Button>
      <Button disabled>Snooze</Button>
      <Button kind="quiet" disabled>
        Cancel
      </Button>
      <Button kind="danger" disabled>
        Remove
      </Button>
    </div>
  ),
};

const cells = [
  { name: "Light, roomy", classes: "light" },
  { name: "Light, compact", classes: "light compact" },
  { name: "Dark, roomy", classes: "dark" },
  { name: "Dark, compact", classes: "dark compact" },
];

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <div className="grid grid-cols-2 gap-4">
      {cells.map((cell) => (
        <div
          key={cell.name}
          className={`${cell.classes} rounded-md border border-line bg-bg p-4 text-text`}
        >
          <HeemIconProvider small>
            <p className="type-caption mb-3 text-text-2">{cell.name}</p>
            <div className="flex flex-wrap items-center gap-2">
              <Button kind="primary">Save</Button>
              <Button>Snooze</Button>
              <Button kind="quiet">Cancel</Button>
              <Button kind="danger">Remove</Button>
              <Button kind="primary" icon={<Plus />}>
                Add
              </Button>
              <Button disabled>Off</Button>
            </div>
          </HeemIconProvider>
        </div>
      ))}
    </div>
  ),
};
