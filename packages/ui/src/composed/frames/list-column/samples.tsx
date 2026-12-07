import {
  type Icon as PhosphorIcon,
  DeviceMobile,
  DeviceTablet,
  Desktop,
} from "@heem/assets/icons";
import { Dot } from "../../../core/badge/Badge";
import { Icon, IconBox } from "../../../core/icon/Icon";
import type { ListColumnGroup, ListColumnItem } from "./ListColumn";

// Story-only data for the list column pages. Not part of the library.

/** An icon box as the leading part of an item. */
export function iconLead(icon: PhosphorIcon) {
  return (
    <IconBox>
      <Icon icon={icon} small />
    </IconBox>
  );
}

function device(
  id: string,
  title: string,
  description: string,
  icon: PhosphorIcon,
  dot: "success" | "neutral" | "warning",
): ListColumnItem {
  return {
    id,
    title,
    description,
    lead: iconLead(icon),
    end: <Dot kind={dot} />,
  };
}

export const devices = {
  bedroom: device(
    "bedroom",
    "Bedroom tablet",
    "Waiting · Household tablet",
    DeviceTablet,
    "warning",
  ),
  samsPhone: device(
    "sams-phone",
    "Sam’s phone",
    "Waiting · Phone",
    DeviceMobile,
    "warning",
  ),
  kitchen: device(
    "kitchen",
    "Kitchen tablet",
    "Online · Household tablet",
    DeviceTablet,
    "success",
  ),
  livingRoom: device(
    "living-room",
    "Living room tablet",
    "Offline · Household tablet",
    DeviceTablet,
    "neutral",
  ),
  office: device(
    "office",
    "Office desktop",
    "Online · Desktop",
    Desktop,
    "success",
  ),
  mayasPhone: device(
    "mayas-phone",
    "Maya’s phone",
    "Offline · Phone",
    DeviceMobile,
    "neutral",
  ),
};

export const waitingGroup: ListColumnGroup = {
  id: "waiting",
  label: "Waiting for approval",
  waiting: true,
  items: [devices.bedroom],
};

/** The devices of the three-column pages: one waits, four are listed. */
export function deviceGroups(
  patch: Record<string, Partial<ListColumnItem>> = {},
): ListColumnGroup[] {
  const groups: ListColumnGroup[] = [
    waitingGroup,
    {
      id: "all",
      label: "All devices",
      items: [
        devices.kitchen,
        devices.livingRoom,
        devices.office,
        devices.mayasPhone,
      ],
    },
  ];
  return groups.map((group) => ({
    ...group,
    items: group.items.map((one) => ({ ...one, ...patch[one.id] })),
  }));
}
