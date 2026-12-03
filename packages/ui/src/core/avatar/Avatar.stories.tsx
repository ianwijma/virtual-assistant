import type { Meta, StoryObj } from "@storybook/react-vite";
import type { ReactNode } from "react";
import { Cell } from "../shared/stories";
import { StoryGrid } from "../story/StoryGrid";
import { Backdrop, Glass, Surface } from "../surface/Surface";
import {
  AccountChoice,
  Avatar,
  type AvatarSize,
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

const cells = "flex flex-wrap items-end gap-4";
const cellsTop = "flex flex-wrap items-start gap-4";

const pseudo = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    focusVisible: ['[data-state="focus"]'],
  },
};

function OnGlass({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-lg p-6">
      <Glass className="p-6">{children}</Glass>
    </Backdrop>
  );
}

function OnPlain({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="compact rounded-lg p-6">
      <Surface className="p-6">{children}</Surface>
    </Backdrop>
  );
}

export const APerson: Story = {
  name: "A person",
  render: () => (
    <OnGlass>
      <div className="flex flex-col gap-3">
        <div className={cells}>
          {people.map((p) => (
            <Cell key={p.name} caption={p.name}>
              <Avatar size={24} className={p.accent} name={p.name}>
                {p.initial}
              </Avatar>
            </Cell>
          ))}
        </div>
        <span className="type-label text-text-2">
          24, initial and photo below
        </span>
        <div className={cells}>
          {people.map((p) => (
            <Cell key={p.name} caption={p.name}>
              <Avatar size={44} className={p.accent} name={p.name}>
                {p.initial}
              </Avatar>
            </Cell>
          ))}
          {people.map((p) => (
            <Cell key={`${p.name}-photo`} caption={p.name}>
              <Avatar size={44} photo className={p.accent} name={p.name} />
            </Cell>
          ))}
        </div>
      </div>
    </OnGlass>
  ),
};

export const AllFourSizes: Story = {
  name: "All four sizes",
  render: () => (
    <OnGlass>
      <div className={cells}>
        {([24, 32, 44, 64] as AvatarSize[]).map((size) => (
          <Cell key={size} caption={String(size)}>
            <Avatar size={size} className="accent-tide">
              A
            </Avatar>
          </Cell>
        ))}
        {([24, 32, 44, 64] as AvatarSize[]).map((size) => (
          <Cell key={`${size}-photo`} caption={`${size}, photo`}>
            <Avatar size={size} photo className="accent-ember" />
          </Cell>
        ))}
      </div>
    </OnGlass>
  ),
};

function Choice({
  person,
  chosen,
  state,
}: {
  person: (typeof people)[number];
  chosen?: boolean;
  state?: "hover" | "focus";
}) {
  return (
    <AccountChoice
      chosen={chosen}
      name={person.name}
      // As on the page, only the chosen one takes the person's accent for its ground.
      className={chosen ? person.accent : undefined}
      data-state={state}
      avatar={
        <Avatar size={44} className={person.accent}>
          {person.initial}
        </Avatar>
      }
    />
  );
}

const [alex, sam, jo, kit] = people;

export const TheAccountSwitchOnGlass: Story = {
  name: "The account switch, a stack and a line, on glass",
  parameters: pseudo,
  render: () => (
    <OnGlass>
      <div className={cellsTop}>
        <Cell caption="Rest">
          <Choice person={alex} />
        </Cell>
        <Cell caption="Pointed at">
          <Choice person={sam} state="hover" />
        </Cell>
        <Cell caption="Chosen">
          <Choice person={jo} chosen />
        </Cell>
        <Cell caption="Focus">
          <Choice person={kit} state="focus" />
        </Cell>
        <Cell caption="Stack">
          <AvatarStack>
            <Avatar photo className="accent-tide" />
            <Avatar className="accent-ember">S</Avatar>
            <Avatar className="accent-aurora">J</Avatar>
            <Avatar className="accent-moss">K</Avatar>
          </AvatarStack>
        </Cell>
        <Cell caption="Stack, 24">
          <AvatarStack>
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
    </OnGlass>
  ),
};

export const TheAccountSwitchOnAPlainSurface: Story = {
  name: "The account switch, a stack and a line, on a plain surface",
  render: () => (
    <OnPlain>
      <div className={cellsTop}>
        <Cell caption="Rest">
          <Choice person={alex} />
        </Cell>
        <Cell caption="Chosen">
          <Choice person={jo} chosen />
        </Cell>
        <Cell caption="Stack">
          <AvatarStack>
            <Avatar photo className="accent-tide" />
            <Avatar className="accent-ember">S</Avatar>
            <Avatar className="accent-aurora">J</Avatar>
          </AvatarStack>
        </Cell>
        <Cell caption="Line">
          <AvatarLine
            name="Alex"
            detail="Admin"
            avatar={<Avatar className="accent-tide">A</Avatar>}
          />
        </Cell>
      </div>
    </OnPlain>
  ),
};

export const TheCharacter: Story = {
  name: "The character (a placeholder)",
  render: () => (
    <OnGlass>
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
    </OnGlass>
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
          {([24, 32, 44, 64] as AvatarSize[]).map((size) => (
            <Avatar key={size} size={size} className="accent-tide">
              A
            </Avatar>
          ))}
          <Avatar size={44} photo className="accent-ember" />
        </div>
        <Glass className="flex flex-wrap items-center gap-4 p-3">
          <Choice person={jo} chosen />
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
        </Glass>
        <Surface className="flex flex-wrap items-center gap-4 p-3">
          <Choice person={alex} />
          <AvatarStack>
            <Avatar photo className="accent-tide" />
            <Avatar className="accent-ember">S</Avatar>
            <Avatar className="accent-aurora">J</Avatar>
          </AvatarStack>
        </Surface>
      </div>
    </StoryGrid>
  ),
};
