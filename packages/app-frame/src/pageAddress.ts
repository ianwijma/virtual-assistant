// What the address of each page of the frame is called, where the device around
// it has addresses (a browser): `timeline`, `lists/<list id>`, `settings/look`.
import { listIdOfSlotKey, listSlotKey, screenAreas } from "@heem/screens";
import type { AppPlatform } from "./platform/platform";
import { listeningPageId, settingsGroups } from "./settings/store";

/**
 * A page of the frame. The settings without a group: the list of groups.
 * `groupId` can also be `listeningPageId`.
 */
export type FramePage =
  | { screen: "main"; areaKey: string }
  | { screen: "settings"; groupId?: string };

const SETTINGS = "settings";
const LISTS = "lists";

export function addressOf(page: FramePage): string {
  if (page.screen === "settings") {
    return page.groupId === undefined
      ? SETTINGS
      : `${SETTINGS}/${page.groupId}`;
  }
  const listId = listIdOfSlotKey(page.areaKey);
  return listId === undefined
    ? page.areaKey
    : `${LISTS}/${encodeURIComponent(listId)}`;
}

type Parts = Pick<
  AppPlatform,
  | "canTalk"
  | "registrationForm"
  | "leftOutAreas"
  | "commandKeys"
  | "assistantWindowSettings"
  | "listening"
  | "enrolment"
  | "phoneSettings"
  | "webAppListening"
  | "cardText"
  | "systemNotifications"
  | "appUpdate"
>;

/** Whether this app has the group. What a person has of their own counts. */
function hasGroup(groupId: string, parts: Parts): boolean {
  switch (groupId) {
    case "shortcuts":
      return parts.commandKeys !== undefined;
    case "assistant_window":
      return parts.assistantWindowSettings !== undefined;
    case "voice":
      return !!(parts.listening ?? parts.enrolment ?? parts.phoneSettings);
    case "notifications":
      return !!(parts.cardText ?? parts.systemNotifications);
    case "sound":
      // As the settings show it: a browser plays none of these sounds.
      return parts.canTalk && parts.registrationForm() !== "web_app";
    case "updates":
      return parts.appUpdate !== undefined;
    default:
      return settingsGroups.some((group) => group.group_id === groupId);
  }
}

/** The page at an address. None for one that this app does not know. */
export function pageAt(
  address: string | undefined,
  parts: Parts,
): FramePage | undefined {
  if (address === undefined) return undefined;
  if (address === `${SETTINGS}/${listeningPageId}` && parts.webAppListening) {
    return { screen: "settings", groupId: listeningPageId };
  }
  const [first, second, ...rest] = address.split("/");
  if (rest.length > 0 || second === "") return undefined;
  let name: string | undefined;
  try {
    name = second && decodeURIComponent(second);
  } catch {
    return undefined;
  }
  if (first === SETTINGS) {
    return name === undefined || hasGroup(name, parts)
      ? { screen: "settings", groupId: name }
      : undefined;
  }
  if (name !== undefined) {
    return first === LISTS
      ? { screen: "main", areaKey: listSlotKey(name) }
      : undefined;
  }
  const isArea =
    screenAreas.some(({ key }) => key === first) &&
    !parts.leftOutAreas?.includes(first);
  return isArea ? { screen: "main", areaKey: first } : undefined;
}

const isInSettings = (address: string) => address.split("/")[0] === SETTINGS;

/**
 * How many pages back the last one outside the settings is. None when nothing
 * came before the settings. `before`: the addresses, the nearest first.
 */
export function stepsOutOfSettings(
  before: readonly string[],
): number | undefined {
  const at = before.findIndex((address) => !isInSettings(address));
  return at < 0 ? undefined : at + 1;
}

/** The same for the list of groups, in this visit to the settings. */
export function stepsToGroupList(
  before: readonly string[],
): number | undefined {
  const at = before.findIndex(
    (address) => address === SETTINGS || !isInSettings(address),
  );
  return before[at] === SETTINGS ? at + 1 : undefined;
}
