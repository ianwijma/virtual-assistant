import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Button } from "../button/Button";
import { StoryGrid } from "../story/StoryGrid";
import { Wallpaper } from "../story/stories";
import { Backdrop, Glass, type GlassProps, Scrim, Surface } from "./Surface";

const meta: Meta<typeof Surface> = {
  title: "Core/Surface",
  component: Surface,
};
export default meta;
type Story = StoryObj<typeof Surface>;

const slab = "flex min-h-[96px] flex-col justify-end gap-1 p-pad";
const slabs = "grid grid-cols-2 gap-[14px]";

function Words({ title, note }: { title: string; note: string }) {
  return (
    <>
      <span className="type-body-strong">{title}</span>
      <span className="type-label text-text-2">{note}</span>
    </>
  );
}

function GlassSlab(props: GlassProps & { title: string; note: string }) {
  const { title, note, ...rest } = props;
  return (
    <Glass className={slab} {...rest}>
      <Words title={title} note={note} />
    </Glass>
  );
}

function Ground({ children, wall }: { children: ReactNode; wall?: boolean }) {
  const Base = wall ? Wallpaper : Backdrop;
  // The padding of a stage on the approved page.
  return (
    <Base className="rounded-[20px] px-[20px] pt-4 pb-[20px]">{children}</Base>
  );
}

export const TheFourSurfaces: Story = {
  name: "The four surfaces",
  render: () => (
    <Ground>
      <div className={slabs}>
        <GlassSlab title="Glass" note="Bars and cards" />
        <GlassSlab
          thick
          title="Thick glass"
          note="The launcher, sheets, menus"
        />
        <Surface className={slab}>
          <Words title="Plain surface" note="Lists, logs and text" />
        </Surface>
        <Surface className={slab}>
          <Surface level={2} className="flex flex-col justify-end gap-1 p-pad">
            <Words title="Plain box" note="An area inside plain content" />
          </Surface>
        </Surface>
      </div>
    </Ground>
  ),
};

export const OverAPhoto: Story = {
  name: "Over a photo",
  render: () => (
    <Ground wall>
      <div className={slabs}>
        <GlassSlab title="Glass" note="Pasta timer, 7 minutes left" />
        <GlassSlab
          thick
          title="Thick glass"
          note="Pasta timer, 7 minutes left"
        />
      </div>
    </Ground>
  ),
};

export const WhenGlassIsNotPossible: Story = {
  name: "When glass is not possible",
  render: () => (
    <div className="flex flex-col gap-4">
      <Ground>
        <div className={slabs}>
          <GlassSlab
            fallback="no-blur"
            title="Glass, no blur"
            note="A flat tint"
          />
          <GlassSlab
            thick
            fallback="no-blur"
            title="Thick glass, no blur"
            note="A flat tint"
          />
        </div>
      </Ground>
      <Ground>
        <div className={slabs}>
          <GlassSlab
            fallback="solid"
            title="Glass, solid"
            note="Reduced transparency"
          />
          <GlassSlab
            thick
            fallback="solid"
            title="Thick glass, solid"
            note="Reduced transparency"
          />
        </div>
      </Ground>
    </div>
  ),
};

export const TheDimmedLayer: Story = {
  name: "The dimmed layer",
  render: () => (
    <Ground>
      <div className="relative min-h-[190px]">
        <Surface className={`${slab} min-h-[190px] justify-start`}>
          <Words title="Shopping list" note="Milk, eggs, rice, olive oil" />
        </Surface>
        <Scrim className="absolute inset-[0px] rounded-lg" />
        <Glass
          thick
          className="absolute top-1/2 left-1/2 flex w-[70%] -translate-x-1/2 -translate-y-1/2 flex-col gap-3 p-pad"
        >
          <span className="type-body-strong">Remove the shopping list?</span>
          <div className="flex gap-2 [&>button]:min-w-[0][&>button]:flex-1">
            <Button kind="danger">Remove</Button>
            <Button>Keep</Button>
          </div>
        </Glass>
      </div>
    </Ground>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-3">
        <div className="flex flex-col gap-2">
          <GlassSlab title="Glass" note="Bars and cards" />
          <GlassSlab thick title="Thick glass" note="Sheets, menus" />
          <Surface className={slab}>
            <Words title="Plain surface" note="Lists, logs and text" />
          </Surface>
        </div>
      </Backdrop>
    </StoryGrid>
  ),
};
