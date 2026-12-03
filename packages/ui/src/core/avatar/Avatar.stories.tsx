import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import {
  AccountChoice,
  Avatar,
  AvatarLine,
  AvatarStack,
  Character,
} from "./Avatar";

const meta: Meta<typeof Avatar> = { title: "Core/Avatar", component: Avatar };
export default meta;
type Story = StoryObj<typeof Avatar>;

const people = [
  { name: "Alex", initial: "A", accent: "accent-tide" },
  { name: "Sam", initial: "S", accent: "accent-ember" },
  { name: "Jo", initial: "J", accent: "accent-aurora" },
  { name: "Kit", initial: "K", accent: "accent-moss" },
];

function Cell({ caption, children }: { caption: string; children: ReactNode }) {
  return (
    <figure className="m-0 flex flex-col items-center gap-2">
      {children}
      <figcaption className="type-caption text-text-2">{caption}</figcaption>
    </figure>
  );
}

const cells = "flex flex-wrap items-start gap-6";

function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass className="p-6">{children}</Glass>
    </Backdrop>
  );
}

function OnPlain({ children }: { children: ReactNode }) {
  return (
    <div className="compact">
      <Surface className="p-6">{children}</Surface>
    </div>
  );
}

function APerson() {
  return (
    <div className="flex flex-col gap-4">
      <div className={cells}>
        {people.map((p) => (
          <Cell key={p.name} caption={p.name}>
            <Avatar size={24} className={p.accent} name={p.name}>
              {p.initial}
            </Avatar>
          </Cell>
        ))}
      </div>
      <span className="type-caption text-text-2">
        24, initial and photo below
      </span>
      <div className={cells}>
        {[32, 44, 64].map((size) => (
          <div key={size} className={cells}>
            {people.map((p) => (
              <Cell key={p.name} caption={`${p.name}, ${size}`}>
                <Avatar
                  size={size as 32 | 44 | 64}
                  className={p.accent}
                  name={p.name}
                >
                  {p.initial}
                </Avatar>
              </Cell>
            ))}
          </div>
        ))}
      </div>
      <div className={cells}>
        {people.map((p) => (
          <Cell key={p.name} caption={p.name}>
            <Avatar size={44} photo className={p.accent} name={p.name} />
          </Cell>
        ))}
      </div>
    </div>
  );
}

export const APersonOnGlass: Story = {
  name: "A person, on glass",
  render: () => (
    <OnGlass>
      <APerson />
    </OnGlass>
  ),
};

export const APersonOnAPlainSurface: Story = {
  name: "A person, on a plain surface",
  render: () => (
    <OnPlain>
      <APerson />
    </OnPlain>
  ),
};

function Switch({ ground }: { ground: "glass" | "plain" }) {
  return (
    <div className="flex flex-col gap-6">
      <div className={cells}>
        <Cell caption="Rest">
          <AccountChoice
            name="Alex"
            className="accent-tide"
            avatar={
              <Avatar size={44} className="accent-tide">
                A
              </Avatar>
            }
          />
        </Cell>
        <Cell caption="Chosen">
          <AccountChoice
            chosen
            name="Jo"
            className="accent-aurora"
            avatar={
              <Avatar size={44} className="accent-aurora">
                J
              </Avatar>
            }
          />
        </Cell>
        <Cell caption="Stack">
          <AvatarStack ground={ground}>
            <Avatar photo className="accent-tide" />
            <Avatar className="accent-ember">S</Avatar>
            <Avatar className="accent-aurora">J</Avatar>
            <Avatar className="accent-moss">K</Avatar>
          </AvatarStack>
        </Cell>
        <Cell caption="Stack, 24">
          <AvatarStack ground={ground}>
            <Avatar size={24} className="accent-tide">
              A
            </Avatar>
            <Avatar size={24} className="accent-ember">
              S
            </Avatar>
            <Avatar size={24} className="accent-aurora">
              J
            </Avatar>
          </AvatarStack>
        </Cell>
        <Cell caption="Line">
          <AvatarLine
            name="Sam"
            detail="Family, Kitchen tablet"
            avatar={<Avatar photo className="accent-ember" />}
          />
        </Cell>
      </div>
      <p className="type-caption text-text-2">
        Point at the first two, or press Tab, to see the ground and the focus
        ring.
      </p>
      <div className={cells}>
        <Cell caption="Pointed at (hover)">
          <AccountChoice
            name="Sam"
            className="accent-ember"
            avatar={
              <Avatar size={44} className="accent-ember">
                S
              </Avatar>
            }
          />
        </Cell>
        <Cell caption="Focus (Tab)">
          <AccountChoice
            name="Kit"
            className="accent-moss"
            avatar={
              <Avatar size={44} className="accent-moss">
                K
              </Avatar>
            }
          />
        </Cell>
      </div>
    </div>
  );
}

export const TheAccountSwitchOnGlass: Story = {
  name: "The account switch, a stack and a line, on glass",
  render: () => (
    <OnGlass>
      <Switch ground="glass" />
    </OnGlass>
  ),
};

export const TheAccountSwitchOnAPlainSurface: Story = {
  name: "The account switch, a stack and a line, on a plain surface",
  render: () => (
    <OnPlain>
      <Switch ground="plain" />
    </OnPlain>
  ),
};

export const TheCharacter: Story = {
  name: "The character (a placeholder)",
  render: () => (
    <div className={cells}>
      <Cell caption="Small, in a row">
        <Character size={20} />
      </Cell>
      <Cell caption="Regular">
        <Character size={32} />
      </Cell>
      <Cell caption="Listening">
        <Character size={32} listening />
      </Cell>
      <Cell caption="Muted">
        <Character size={32} muted />
      </Cell>
      <Cell caption="Large">
        <Character size={64} />
      </Cell>
    </div>
  ),
};

// Ignores the toolbar: each cell sets its own scheme and density.
export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          {[24, 32, 44, 64].map((size) => (
            <Avatar
              key={size}
              size={size as AvatarSizeNumber}
              className="accent-tide"
            >
              A
            </Avatar>
          ))}
          <Avatar size={44} photo className="accent-ember" />
        </div>
        <div className="flex flex-wrap items-center gap-4">
          <AccountChoice
            chosen
            name="Jo"
            className="accent-aurora"
            avatar={
              <Avatar size={44} className="accent-aurora">
                J
              </Avatar>
            }
          />
          <AvatarStack>
            <Avatar photo className="accent-tide" />
            <Avatar className="accent-ember">S</Avatar>
            <Avatar className="accent-aurora">J</Avatar>
          </AvatarStack>
          <AvatarLine
            name="Alex"
            detail="Admin"
            avatar={<Avatar className="accent-tide">A</Avatar>}
          />
        </div>
      </div>
    </StoryGrid>
  ),
};

type AvatarSizeNumber = 24 | 32 | 44 | 64;
