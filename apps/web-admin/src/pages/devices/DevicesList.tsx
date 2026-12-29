import {
  Browser,
  Desktop,
  DeviceMobile,
  DeviceTablet,
  Plus,
  SlidersHorizontal,
} from "@heem/assets/icons";
import type {
  DeviceForm,
  DeviceKind,
  ListedDevice,
  ListedInvite,
  WaitingDevice,
} from "@heem/bridge";
import {
  Button,
  Dot,
  EmptyLine,
  Icon,
  IconBox,
  Label,
  List,
  Row,
} from "@heem/ui";

const FORMS = {
  phone: { word: "phone", icon: DeviceMobile },
  tablet: { word: "tablet", icon: DeviceTablet },
  desktop: { word: "computer", icon: Desktop },
  web_app: { word: "web app", icon: Browser },
  admin_panel: { word: "admin panel", icon: SlidersHorizontal },
};

/**
 * The words for a device: "Household tablet". One that never said its form is a
 * "device". An admin panel is always a person's, so it does not say so (decision 2609).
 */
export function kindLabel(kind: DeviceKind, form?: DeviceForm): string {
  if (form === "admin_panel") return "Admin panel";
  const word = form ? FORMS[form].word : "device";
  return `${kind === "household" ? "Household" : "Personal"} ${word}`;
}

/** The icon of a device's form. Without one: a tablet for the household, else a desktop. */
export function kindIcon(kind: DeviceKind, form?: DeviceForm) {
  return FORMS[form ?? (kind === "household" ? "tablet" : "desktop")].icon;
}

/** A date and time of a milliseconds-since-epoch stamp, in the reader's language. */
export function whenWords(stamp: number): string {
  return new Date(stamp).toLocaleString([], {
    dateStyle: "short",
    timeStyle: "short",
  });
}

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
  /** Devices that asked to join, by id, name and form. */
  waiting: Pick<WaitingDevice, "device" | "name" | "form">[];
  invites: ListedInvite[];
  chosenId?: string;
  onChoose: (device: string) => void;
  onInvite: () => void;
  onWithdraw: (code: string) => void;
  /** A member sees only the devices list: no waiting devices, invites or invite button. */
  member?: boolean;
};

/**
 * The devices, for the Frame's list column (the Frame draws the heading):
 * waiting devices, all devices and the open invites, as plain lists.
 */
export function DevicesList(props: DevicesListProps) {
  const { devices, chosenId, onChoose, onInvite, member } = props;
  const waiting = member ? [] : props.waiting;
  const invites = member ? [] : props.invites;
  const signedIn = devices.filter((one) => !one.revoked);
  return (
    <>
      <div className="flex min-h-[0] flex-1 flex-col gap-2 overflow-auto">
        {waiting.length > 0 ? (
          <div className="flex flex-col">
            <Label>Waiting for approval</Label>
            <List>
              {waiting.map((one) => (
                <Row
                  key={one.device}
                  leading={
                    <IconBox>
                      <Icon icon={kindIcon("household", one.form)} small />
                    </IconBox>
                  }
                  title={one.name}
                  description={`Waiting · ${kindLabel("household", one.form)}`}
                  end={<Dot kind="warning" label="Waiting" />}
                  selected={one.device === chosenId}
                  onClick={() => onChoose(one.device)}
                />
              ))}
            </List>
          </div>
        ) : null}
        {signedIn.length === 0 ? (
          <EmptyLine>No devices yet.</EmptyLine>
        ) : (
          <div className="flex flex-col">
            <Label>All devices</Label>
            <List>
              {signedIn.map((one) => (
                <Row
                  key={one.device}
                  leading={
                    <IconBox>
                      <Icon icon={kindIcon(one.kind, one.form)} small />
                    </IconBox>
                  }
                  title={one.name}
                  description={`${one.connected ? "Online" : "Offline"} · ${kindLabel(one.kind, one.form)}`}
                  end={
                    <Dot
                      kind={one.connected ? "success" : "neutral"}
                      label={one.connected ? "Online" : "Offline"}
                    />
                  }
                  selected={one.device === chosenId}
                  onClick={() => onChoose(one.device)}
                />
              ))}
            </List>
          </div>
        )}
        {/* Provisional: open invites sit in the list as a group, each with Withdraw (Q4). */}
        {invites.length > 0 ? (
          <div className="flex flex-col">
            <Label>Invites</Label>
            <List>
              {invites.map((invite) => (
                <Row
                  key={invite.code}
                  title={invite.code}
                  description={inviteLine(invite)}
                  end={
                    <Button
                      kind="quiet"
                      onClick={() => props.onWithdraw(invite.code)}
                    >
                      Withdraw
                    </Button>
                  }
                />
              ))}
            </List>
          </div>
        ) : null}
      </div>
      {member ? null : (
        <Button
          kind="quiet"
          icon={<Plus />}
          className="self-start"
          onClick={onInvite}
        >
          Invite a household device
        </Button>
      )}
    </>
  );
}
