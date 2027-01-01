import type {
  Bridge,
  Capabilities,
  DeviceFound,
  DeviceInviteCreated,
  DeviceInvitesListed,
  DevicesListed,
  HouseholdListNames,
  ListedDevice,
  ListedInvite,
  ListedRoom,
  NotSignedIn,
  OpenWithoutSignIn,
  PersonFound,
  RoomsListed,
  SettingsValues,
  SettingsWritten,
  SettingValue,
  WaitingDevice,
  WaitingDevices,
} from "@heem/bridge";
import { nameOf } from "../member/memberCalls";
import type { PinnableList } from "./PinnedAreasPicker";

/** One device as the page shows it: the list entry, what it can do and its assistants. */
export type DeviceRecord = {
  device: ListedDevice;
  capabilities: Capabilities;
  assistants: string[];
};

/** The calls of the devices pages. */
export type DevicesApi = {
  listDevices(): Promise<ListedDevice[]>;
  listWaiting(): Promise<WaitingDevice[]>;
  /** The pages and apps that are open without a sign-in. Admins only. */
  listNotSignedIn(): Promise<OpenWithoutSignIn[]>;
  getDevice(device: string): Promise<DeviceRecord>;
  rename(device: string, name: string): Promise<void>;
  /** An empty room name takes the device out of its room. */
  setRoom(device: string, roomName: string): Promise<void>;
  approve(device: string): Promise<void>;
  revoke(device: string): Promise<void>;
  listRooms(): Promise<ListedRoom[]>;
  /** The name of the person a personal device belongs to. */
  personName(person: string): Promise<string>;
  /** The household's own lists, without the private ones. */
  listPinnableLists(): Promise<PinnableList[]>;
  /** `validUntil` is in milliseconds since the Unix epoch. */
  createInvite(
    maxDevices?: number,
    validUntil?: number,
  ): Promise<DeviceInviteCreated>;
  listInvites(): Promise<ListedInvite[]>;
  withdrawInvite(code: string): Promise<void>;
  readSettings(device: string, keys: string[]): Promise<SettingValue[]>;
  /** The household's values of these keys. */
  readHouseholdSettings(keys: string[]): Promise<SettingValue[]>;
  /** Gives the keys the server did not save; the rest were written. */
  writeSettings(device: string, values: SettingValue[]): Promise<string[]>;
};

/** One line for a reply that is not the one asked for. */
function refusal(answer: { type: string; body: unknown }): Error {
  if (answer.type === "permission.denied") {
    return new Error("Only an admin may do this.");
  }
  const { reason, detail } = (answer.body ?? {}) as {
    reason?: string;
    detail?: string;
  };
  if (answer.type === "admin.refused") {
    return new Error(
      reason === "not_found"
        ? "The server did not find this device."
        : reason === "invalid_value"
          ? "The server did not accept this value."
          : `The server refused this${detail ? `: ${detail}` : "."}`,
    );
  }
  return new Error("The server did not answer as expected.");
}

/** The devices of the real server. Rejects with one line when it refuses. */
export function createDevicesApi(bridge: Bridge): DevicesApi {
  return {
    async listDevices() {
      const answer = await bridge.request("devices.list", {});
      if (answer.type !== "devices.listed") throw refusal(answer);
      return (answer.body as DevicesListed).devices;
    },
    async listWaiting() {
      const answer = await bridge.request("devices.list_waiting", {});
      if (answer.type !== "devices.waiting_list") throw refusal(answer);
      return (answer.body as WaitingDevices).devices;
    },
    async listNotSignedIn() {
      const answer = await bridge.request("devices.list_not_signed_in", {});
      if (answer.type !== "devices.not_signed_in") throw refusal(answer);
      return (answer.body as NotSignedIn).open_without_sign_in;
    },
    async getDevice(device) {
      const answer = await bridge.request("devices.get", { device });
      if (answer.type !== "devices.record") throw refusal(answer);
      const found = answer.body as DeviceFound;
      return {
        device: found.device,
        capabilities: found.capabilities,
        assistants: found.assistants,
      };
    },
    async rename(device, name) {
      const answer = await bridge.request("devices.rename", { device, name });
      if (answer.type !== "devices.done") throw refusal(answer);
    },
    async setRoom(device, roomName) {
      const room_name = roomName.trim() === "" ? undefined : roomName.trim();
      const answer = await bridge.request("devices.set_room", {
        device,
        room_name,
      });
      if (answer.type !== "devices.done") throw refusal(answer);
    },
    async approve(device) {
      const answer = await bridge.request("devices.approve", { device });
      if (answer.type !== "devices.done") throw refusal(answer);
    },
    async revoke(device) {
      const answer = await bridge.request("devices.revoke", { device });
      if (answer.type !== "devices.done") throw refusal(answer);
    },
    async listRooms() {
      const answer = await bridge.request("rooms.list", {});
      if (answer.type !== "rooms.listed") throw refusal(answer);
      return (answer.body as RoomsListed).rooms;
    },
    async personName(person) {
      const answer = await bridge.request("people.get", { person });
      if (answer.type !== "people.record") throw refusal(answer);
      return nameOf((answer.body as PersonFound).person);
    },
    async listPinnableLists() {
      // Not `lists.household_read`: that one reads everyone's private lists.
      const answer = await bridge.request("lists.household_names_read", {});
      if (answer.type !== "lists.household_names") throw refusal(answer);
      return (answer.body as HouseholdListNames).lists.map((one) => ({
        listId: one.list_id,
        listName: one.list_name,
      }));
    },
    async createInvite(maxDevices, validUntil) {
      const answer = await bridge.request("devices.invite_create", {
        max_devices: maxDevices,
        valid_until: validUntil,
      });
      if (answer.type !== "devices.invite_created") throw refusal(answer);
      return answer.body as DeviceInviteCreated;
    },
    async listInvites() {
      const answer = await bridge.request("devices.invite_list", {});
      if (answer.type !== "devices.invites") throw refusal(answer);
      return (answer.body as DeviceInvitesListed).invites;
    },
    async withdrawInvite(code) {
      const answer = await bridge.request("devices.invite_withdraw", { code });
      if (answer.type !== "devices.done") throw refusal(answer);
    },
    async readSettings(device, keys) {
      const answer = await bridge.request("settings.read", {
        owner: { type: "device", device },
        setting_keys: keys,
      });
      if (answer.type !== "settings.values") throw refusal(answer);
      return (answer.body as SettingsValues).values;
    },
    async readHouseholdSettings(keys) {
      const answer = await bridge.request("settings.read", {
        owner: { type: "household" },
        setting_keys: keys,
      });
      if (answer.type !== "settings.values") throw refusal(answer);
      return (answer.body as SettingsValues).values;
    },
    async writeSettings(device, values) {
      const answer = await bridge.request("settings.write", {
        owner: { type: "device", device },
        values,
      });
      if (answer.type !== "settings.written") throw refusal(answer);
      return (answer.body as SettingsWritten).denied;
    },
  };
}
