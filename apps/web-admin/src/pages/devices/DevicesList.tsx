import { DeviceMobile, DeviceTablet } from "@heem/assets/icons";
import type { DeviceKind, ListedDevice, ListedInvite } from "@heem/bridge";
import {
  Button,
  Dot,
  Icon,
  IconBox,
  ListColumn,
  type ListColumnGroup,
} from "@heem/ui";

/** The words for a kind. The list does not say if it is a phone, a tablet or a desktop. */
export function kindLabel(kind: DeviceKind): string {
  return kind === "household" ? "Household device" : "Personal device";
}

/** A date and time of a milliseconds-since-epoch stamp, in the reader's language. */
export function whenWords(stamp: number): string {
  return new Date(stamp).toLocaleString([], {
    dateStyle: "short",
    timeStyle: "short",
  });
}

const INVITE_PREFIX = "invite:";

function inviteLine(invite: ListedInvite): string {
  const added =
    invite.max_devices === undefined
      ? `${invite.devices_added} added`
      : `${invite.devices_added} of ${invite.max_devices} added`;
  return invite.valid_until === undefined
    ? added
    : `${added} · until ${whenWords(invite.valid_until)}`;
}

export type DevicesListProps = {
  /** Every device the server lists; a revoked one is left out here. */
  devices: ListedDevice[];
  /** Devices that asked to join, by id, name and kind. */
  waiting: { device: string; name: string }[];
  invites: ListedInvite[];
  chosenId?: string;
  onChoose: (device: string) => void;
  onInvite: () => void;
  onWithdraw: (code: string) => void;
};

/** The Devices list column: waiting devices, all devices and the open invites. */
export function DevicesList(props: DevicesListProps) {
  const { devices, waiting, invites, chosenId, onChoose, onInvite } = props;
  const groups: ListColumnGroup[] = [];
  if (waiting.length > 0) {
    groups.push({
      id: "waiting",
      label: "Waiting for approval",
      waiting: true,
      items: waiting.map((one) => ({
        id: one.device,
        title: one.name,
        description: `Waiting · ${kindLabel("household")}`,
        lead: (
          <IconBox>
            <Icon icon={DeviceTablet} small />
          </IconBox>
        ),
        end: <Dot kind="warning" label="Waiting" />,
      })),
    });
  }
  groups.push({
    id: "all",
    label: "All devices",
    items: devices
      .filter((one) => !one.revoked)
      .map((one) => ({
        id: one.device,
        title: one.name,
        description: `${one.connected ? "Online" : "Offline"} · ${kindLabel(one.kind)}`,
        lead: (
          <IconBox>
            <Icon
              icon={one.kind === "household" ? DeviceTablet : DeviceMobile}
              small
            />
          </IconBox>
        ),
        end: (
          <Dot
            kind={one.connected ? "success" : "neutral"}
            label={one.connected ? "Online" : "Offline"}
          />
        ),
      })),
  });
  // Provisional: open invites sit in the list as a group, each with Withdraw (Q4).
  if (invites.length > 0) {
    groups.push({
      id: "invites",
      label: "Invites",
      items: invites.map((invite) => ({
        id: INVITE_PREFIX + invite.code,
        title: invite.code,
        description: inviteLine(invite),
        end: (
          <Button
            kind="quiet"
            onClick={(event) => {
              event.stopPropagation();
              props.onWithdraw(invite.code);
            }}
          >
            Withdraw
          </Button>
        ),
      })),
    });
  }
  return (
    <ListColumn
      title="Devices"
      groups={groups}
      selectedId={chosenId}
      onSelect={(id) => {
        if (!id.startsWith(INVITE_PREFIX)) onChoose(id);
      }}
      addLabel="Invite a household device"
      onAdd={onInvite}
      emptyLine="No devices yet."
    />
  );
}
