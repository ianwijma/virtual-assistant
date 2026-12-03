import {
  Bell,
  ClockCountdown,
  Copy,
  DotsSixVertical,
  Desktop,
  Devices,
  Gear,
  House,
  Image,
  Link,
  MicrophoneSlash,
  PencilSimple,
  Power,
  PushPin,
  TextAa,
  Timer,
  Trash,
  UserCircle,
  Users,
} from "@heem/assets/icons";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { Button } from "../button/Button";
import { Cell } from "../shared/stories";
import { StoryGrid, StoryRow } from "../story/StoryGrid";
import { Backdrop, Surface } from "../surface/Surface";
import { Menu, MenuButton, MenuHeading, MenuItem, MenuSeparator } from "./Menu";

const meta: Meta<typeof Menu> = { title: "Core/Menu", component: Menu };
export default meta;
type Story = StoryObj<typeof Menu>;

const ground = "flex flex-col gap-6";

// The cells line up at their tops, as on the page.
function OnBackdrop({ children }: { children: React.ReactNode }) {
  return (
    <Backdrop className="rounded-xl p-6">
      <div className="flex flex-wrap items-start gap-x-4 gap-y-[14px]">
        {children}
      </div>
    </Backdrop>
  );
}

// The pointer and key states as stills. An item reached by key has the
// focus, and its ground comes from :focus. The page draws it without the
// inset ring that :focus-visible adds by keyboard.
const itemStates = {
  pseudo: {
    hover: ['[data-state="hover"]'],
    focus: ['[data-state="focus"]'],
  },
};

// The tray menu of the desktop.
function TrayItems({
  disabled,
  selected,
}: {
  disabled?: boolean;
  selected?: boolean;
}) {
  return (
    <>
      <MenuItem icon={<House />} keyHint="Ctrl J">
        Open Juno
      </MenuItem>
      <MenuItem
        icon={<MicrophoneSlash />}
        data-state={selected ? "focus" : undefined}
      >
        Mute the microphone
      </MenuItem>
      <MenuItem icon={<Bell />}>Quiet for one hour</MenuItem>
      <MenuSeparator />
      <MenuItem icon={<Gear />} keyHint="Ctrl ,">
        Settings
      </MenuItem>
      {disabled ? (
        <MenuItem icon={<Timer />} disabled>
          Set a timer
        </MenuItem>
      ) : null}
      <MenuItem icon={<Power />} danger>
        Quit Juno
      </MenuItem>
    </>
  );
}

export const Parts: Story = {
  parameters: itemStates,
  render: () => (
    <OnBackdrop>
      <Cell caption="The tray menu of the desktop">
        <Menu label="Juno" className="w-[230px]">
          <TrayItems disabled selected />
        </Menu>
      </Cell>
      <Cell caption="With a header and a ticked item">
        <Menu label="Send to" className="w-[230px]">
          <MenuHeading>Send to</MenuHeading>
          <MenuItem icon={<Devices />} chosen>
            Kitchen tablet
          </MenuItem>
          <MenuItem icon={<Devices />} chosen={false}>
            Living room tablet
          </MenuItem>
          <MenuItem icon={<Desktop />} chosen={false}>
            Office desktop
          </MenuItem>
          <MenuSeparator />
          <MenuItem icon={<Users />} chosen={false}>
            Everyone at home
          </MenuItem>
        </Menu>
      </Cell>
    </OnBackdrop>
  ),
};

function One({
  caption,
  children,
}: {
  caption: string;
  children: React.ReactNode;
}) {
  return (
    <Cell caption={caption}>
      <Menu label={caption} className="w-[210px]">
        {children}
      </Menu>
    </Cell>
  );
}

export const States: Story = {
  parameters: itemStates,
  render: () => (
    <OnBackdrop>
      <One caption="Rest">
        <MenuItem icon={<PencilSimple />}>Rename</MenuItem>
      </One>
      <One caption="Pointed at">
        <MenuItem icon={<PencilSimple />} data-state="hover">
          Rename
        </MenuItem>
      </One>
      <One caption="Selected by key">
        <MenuItem icon={<PencilSimple />} data-state="focus">
          Rename
        </MenuItem>
      </One>
      <One caption="Chosen">
        <MenuItem icon={<PencilSimple />} chosen>
          Rename
        </MenuItem>
      </One>
      <One caption="Disabled">
        <MenuItem icon={<PencilSimple />} disabled>
          Rename
        </MenuItem>
      </One>
      <One caption="Danger">
        <MenuItem icon={<Trash />} danger>
          Remove
        </MenuItem>
      </One>
      <One caption="Danger, pointed at">
        <MenuItem icon={<Trash />} danger data-state="hover">
          Remove
        </MenuItem>
      </One>
      <One caption="With a key hint">
        <MenuItem icon={<Copy />} keyHint="Ctrl C" data-state="hover">
          Copy
        </MenuItem>
      </One>
    </OnBackdrop>
  ),
};

export const Groups: Story = {
  render: () => (
    <OnBackdrop>
      <Cell caption="Dividers only, no headings: a clipboard item that is a link, with the actions every item has, then its own, then remove">
        <Menu label="Clipboard item" className="w-[260px]">
          <MenuItem icon={<Copy />}>Copy</MenuItem>
          <MenuItem icon={<TextAa />}>Paste as plain text</MenuItem>
          <MenuItem icon={<PushPin />}>Pin</MenuItem>
          <MenuSeparator />
          <MenuItem icon={<Link />}>Open link</MenuItem>
          <MenuItem icon={<Image />}>Show QR code</MenuItem>
          <MenuSeparator />
          <MenuItem icon={<Trash />} danger>
            Remove
          </MenuItem>
        </Menu>
      </Cell>
      <Cell caption="Only the later group has a heading, because it needs explaining">
        <Menu label="Picture" className="w-[260px]">
          <MenuItem icon={<Copy />}>Copy</MenuItem>
          <MenuItem icon={<PushPin />}>Pin</MenuItem>
          <MenuSeparator />
          <MenuHeading>A picture</MenuHeading>
          <MenuItem icon={<Image />}>Save to Pictures</MenuItem>
          <MenuItem icon={<Devices />}>Send to Living room tablet</MenuItem>
          <MenuSeparator />
          <MenuItem icon={<Trash />} danger>
            Remove
          </MenuItem>
        </Menu>
      </Cell>
      <Cell caption="One group: no divider and no lines">
        <Menu label="Entry" className="w-[210px]">
          <MenuItem icon={<Copy />}>Copy</MenuItem>
          <MenuItem icon={<PencilSimple />}>Rename</MenuItem>
          <MenuItem icon={<ClockCountdown />}>Snooze</MenuItem>
        </Menu>
      </Cell>
    </OnBackdrop>
  ),
};

export const SizesAndDensity: Story = {
  name: "Sizes and density",
  render: () => (
    <div className={ground}>
      <OnBackdrop>
        <Cell caption="Roomy">
          <Menu label="Juno" className="w-[230px]">
            <TrayItems />
          </Menu>
        </Cell>
      </OnBackdrop>
      <div className="compact">
        <OnBackdrop>
          <Cell caption="Compact">
            <Menu label="Juno" className="w-[230px]">
              <TrayItems />
            </Menu>
          </Cell>
          <Cell caption="Compact, one item">
            <Menu label="Person" className="w-[230px]">
              <MenuItem icon={<UserCircle />}>This is not Alex</MenuItem>
            </Menu>
          </Cell>
        </OnBackdrop>
      </div>
    </div>
  ),
};

function MoreButton({ defaultOpen }: { defaultOpen?: boolean }) {
  return (
    <MenuButton
      label="More actions"
      defaultOpen={defaultOpen}
      trigger={(props) => (
        <Button
          kind="default"
          size="small"
          iconOnly
          aria-label="More actions"
          icon={<DotsSixVertical />}
          {...props}
          ref={props.ref as React.Ref<HTMLButtonElement>}
        />
      )}
    >
      <MenuItem icon={<ClockCountdown />}>Snooze 1 minute</MenuItem>
      <MenuItem icon={<PencilSimple />}>Rename</MenuItem>
      <MenuItem icon={<Devices />}>Move to Living room tablet</MenuItem>
      <MenuSeparator />
      <MenuItem icon={<Trash />} danger>
        Remove the timer
      </MenuItem>
    </MenuButton>
  );
}

// The more actions menu of a timer card, open at the button that was pressed.
export const InUse: Story = {
  name: "In use",
  render: () => (
    <div className="compact">
      <Backdrop className="rounded-xl p-6">
        <Surface className="flex min-h-[260px] w-[300px] flex-col items-start gap-1 p-4">
          <span className="type-body-strong">Pasta timer</span>
          <span className="type-label mb-2 text-text-2">
            4 min left, Kitchen tablet
          </span>
          <MoreButton defaultOpen />
        </Surface>
      </Backdrop>
    </div>
  ),
};

export const OpensOutOfItsButton: Story = {
  name: "How it opens",
  render: () => (
    <Backdrop className="rounded-xl p-6">
      <StoryRow>
        <div className="flex min-h-[300px] gap-10">
          <Cell caption="Unfolds out of the button">
            <MoreButton />
          </Cell>
          <Cell caption="The fallback: grows from the edge">
            <MenuButton
              label="More actions"
              opening="grow"
              trigger={(props) => (
                <Button
                  size="small"
                  iconOnly
                  aria-label="More actions"
                  icon={<DotsSixVertical />}
                  {...props}
                  ref={props.ref as React.Ref<HTMLButtonElement>}
                />
              )}
            >
              <MenuItem icon={<PencilSimple />}>Rename</MenuItem>
              <MenuItem icon={<Copy />}>Copy</MenuItem>
            </MenuButton>
          </Cell>
          <Cell caption="Out of a button at the right edge">
            <MenuButton
              label="More actions"
              align="end"
              trigger={(props) => (
                <Button
                  size="small"
                  iconOnly
                  aria-label="More actions"
                  icon={<DotsSixVertical />}
                  {...props}
                  ref={props.ref as React.Ref<HTMLButtonElement>}
                />
              )}
            >
              <MenuItem icon={<PencilSimple />}>Rename</MenuItem>
              <MenuItem icon={<Copy />}>Copy</MenuItem>
            </MenuButton>
          </Cell>
        </div>
      </StoryRow>
    </Backdrop>
  ),
};

export const LightAndDarkBothDensities: Story = {
  name: "Light and dark, both densities",
  parameters: { ownScheme: true },
  render: () => (
    <StoryGrid>
      <Backdrop className="rounded-lg p-4">
        <Menu label="Juno" className="w-[230px]">
          <TrayItems disabled />
        </Menu>
      </Backdrop>
    </StoryGrid>
  ),
};
