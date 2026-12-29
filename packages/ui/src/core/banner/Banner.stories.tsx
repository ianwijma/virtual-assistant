import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { Button } from "../button/Button";
import { Cell } from "../story/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import { Banner, BannerSlot } from "./Banner";

const meta: Meta<typeof Banner> = { title: "Core/Banner", component: Banner };
export default meta;
type Story = StoryObj<typeof Banner>;

// The padding of a stage on the approved page.
const stage = "rounded-[20px] px-[20px] pt-4 pb-[20px]";

function Banners() {
  return (
    <div className="flex w-full flex-col gap-[10px]">
      <Banner kind="warning" action={<Button size="small">Try again</Button>}>
        Home cannot be reached. Showing the copy from 14:32.
      </Banner>
      <Banner>3 changes are waiting to be sent</Banner>
      <Banner
        kind="news"
        action={<Button size="small">See what is new</Button>}
      >
        Heem 0.0.1-rc.7 is ready
      </Banner>
      <Banner kind="error" action={<Button size="small">Reload</Button>}>
        Someone else changed this. Your change was not saved.
      </Banner>
    </div>
  );
}

export const Kinds: Story = {
  render: () => (
    <div className="flex flex-col gap-6">
      <Backdrop className={stage}>
        <Cell caption="Edge to edge, under the top bar">
          <Banners />
        </Cell>
      </Backdrop>
      <Backdrop className={stage}>
        <Surface className="p-pad">
          <Banners />
        </Surface>
      </Backdrop>
    </div>
  ),
};

export const OneForm: Story = {
  name: "One form",
  render: () => (
    <div className="flex flex-col gap-6">
      <Backdrop className="rounded-lg p-6">
        <div className="max-w-[300px]">
          <Cell caption="Narrow, as on a phone: the words wrap">
            <Banners />
          </Cell>
        </div>
      </Backdrop>
      <Backdrop className="compact rounded-lg p-6">
        <Cell caption="Compact: the desktop and the admin panel">
          <Banners />
        </Cell>
      </Backdrop>
    </div>
  ),
};

export const InUse: Story = {
  name: "In use",
  render: () => (
    <Backdrop className="rounded-lg p-6">
      <Glass className="flex min-h-control items-center rounded-lg px-4 py-2">
        <b className="type-body-strong flex-1">Kitchen tablet</b>
        <span className="type-label text-text-2">3 waiting</span>
      </Glass>
      <div className="h-2" />
      <Banner kind="warning" action={<Button size="small">Try again</Button>}>
        Home cannot be reached. Showing the copy from 14:32.
      </Banner>
      <Surface className="rounded-none border-t-0 p-pad">
        <span className="type-body">Shopping list: milk, eggs, rice</span>
        <br />
        <span className="type-label text-text-2">
          Waiting to send, added by Sam
        </span>
      </Surface>
    </Backdrop>
  ),
};

function Moving() {
  const [open, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-3">
      <Button onClick={() => setOpen(!open)}>
        {open ? "Home answers" : "Lose home"}
      </Button>
      <Surface className="overflow-hidden">
        <BannerSlot open={open}>
          <Banner
            kind="warning"
            action={<Button size="small">Try again</Button>}
          >
            Home cannot be reached. Showing the copy from 14:32.
          </Banner>
        </BannerSlot>
        <div className="p-pad">
          <span className="type-body">Pasta timer, 7 minutes left</span>
        </div>
      </Surface>
    </div>
  );
}

export const Motion: Story = {
  render: () => <Moving />,
};

export const Overview: Story = {
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Banners />
    </StoryGrid>
  ),
};
