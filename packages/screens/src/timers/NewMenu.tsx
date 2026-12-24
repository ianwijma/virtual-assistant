import { Alarm, Bell, Plus, Timer } from "@heem/assets/icons";
import type { TimerKind } from "@heem/bridge";
import {
  Button,
  Icon,
  MenuButton,
  MenuItem,
  type MenuTriggerProps,
  RoundButton,
} from "@heem/ui";

export type NewMenuProps = {
  /** A timer rings: the button goes quiet, so Stop stays the one primary. */
  quiet?: boolean;
  /** The wide page: a small primary button with the menu under it. */
  wide?: boolean;
  onPick: (kind: TimerKind) => void;
  className?: string;
};

// The floating pill is taller than a control, as the board draws it.
const pill = "h-control-lg! px-[28px]! type-heading!";
const quietPill = `${pill} border-glass-edge! bg-glass! text-text! hover:bg-glass-thick! active:bg-glass-thick!`;

/** The one "New" button with its small menu: Timer, Alarm and Reminder. */
export function NewMenu({ quiet, wide, onPick, className }: NewMenuProps) {
  return (
    <MenuButton
      align="end"
      label="New"
      className={className}
      trigger={(props: MenuTriggerProps) =>
        wide ? (
          <Button kind={quiet ? "default" : "primary"} {...props}>
            <Icon icon={Plus} small />
            New
          </Button>
        ) : (
          <RoundButton
            kind="wide"
            icon={<Icon icon={Plus} small />}
            className={quiet ? quietPill : pill}
            {...props}
          >
            New
          </RoundButton>
        )
      }
    >
      <MenuItem
        icon={<Icon icon={Timer} small />}
        onSelect={() => onPick("timer")}
      >
        Timer
      </MenuItem>
      <MenuItem
        icon={<Icon icon={Alarm} small />}
        onSelect={() => onPick("alarm")}
      >
        Alarm
      </MenuItem>
      <MenuItem
        icon={<Icon icon={Bell} small />}
        onSelect={() => onPick("reminder")}
      >
        Reminder
      </MenuItem>
    </MenuButton>
  );
}
