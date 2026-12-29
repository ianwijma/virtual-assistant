// The assistants interface of the pages. `createServerAssistantsApi` speaks to
// the real server; the fake serves previews and tests.

import type {
  AssistantDraft,
  AssistantOwner,
  AssistantRecord,
  Bridge,
  DeviceChoice,
  ElevenLabsVoice,
  WakePhrase,
} from "@heem/bridge";
import type { ProviderName } from "../ai/api";
import { getOwnPerson } from "../member/memberCalls";
import { ask } from "./ask";
import { LAST_ASSISTANT } from "./texts";

export { LAST_ASSISTANT };

/** A module an assistant can be given. A module is given whole. */
export type AssistantModule = {
  moduleName: string;
  title: string;
  description: string;
};

/** Whose an assistant is: the household's, or one person's. */
export type AssistantOwnerChoice =
  | { kind: "household" }
  | { kind: "person"; personId: string };

/** Which devices an assistant is on. */
export type DevicesChoice =
  | { kind: "all" }
  | { kind: "chosen"; deviceIds: string[] };

/** A person an assistant can belong to. */
export type AssistantPerson = {
  personId: string;
  /** Absent when no name is set. */
  personName?: string;
  email: string;
};

/** A device an assistant can be put on. */
export type AssistantDevice = { deviceId: string; deviceName: string };

/** One assistant: identity, brain, abilities and where it is. */
export type Assistant = {
  assistantId: string;
  // Identity
  assistantName: string;
  wakePhrases: string[];
  /** By wake phrase: other spellings it also listens for. */
  otherSpellings: Record<string, string[]>;
  /** A voice of the household's text-to-speech; `null` uses the household voice. */
  voice: string | null;
  language: string;
  figure: string;
  /** What is chosen on the figure, such as its colour, by option name. */
  figureChoices: Record<string, string>;
  personality: string;
  /** How it talks. Empty: as the household chose. */
  wayOfTalking: string;
  // Brain
  providerName: ProviderName | null;
  /** Empty until the provider's default is settled. */
  modelName: string;
  // Abilities
  moduleNames: string[];
  // Assigned to
  owner: AssistantOwnerChoice;
  devices: DevicesChoice;
  /**
   * How alike a voice has to be to be recognised, from 40 to 100; `null`
   * follows the server's default. Only an admin changes it.
   */
  strictnessPercent: number | null;
  /**
   * How it speaks with a voice of ElevenLabs; `null` follows the server's
   * default. Only an admin changes it.
   */
  elevenLabsVoice: ElevenLabsVoice | null;
};

/** What is sent to add an assistant: everything but its id. */
export type NewAssistant = Omit<Assistant, "assistantId">;

export interface AssistantsApi {
  list(): Promise<Assistant[]>;
  /** The cloud company of the household's voice; none when it runs on the server. */
  householdVoiceCompany(): Promise<string | undefined>;
  modules(): Promise<AssistantModule[]>;
  /** The people an assistant can belong to. */
  people(): Promise<AssistantPerson[]>;
  /** The devices an assistant can be put on (removed ones left out). */
  devices(): Promise<AssistantDevice[]>;
  add(assistant: NewAssistant): Promise<Assistant>;
  update(assistant: Assistant): Promise<Assistant>;
  /** Gives the assistant to an owner and puts it on devices. */
  assign(
    assistantId: string,
    owner: AssistantOwnerChoice,
    devices: DevicesChoice,
  ): Promise<Assistant>;
  /** Refuses to remove the last remaining assistant. */
  remove(assistantId: string): Promise<void>;
}

/** What the admin reads for the modules the server names. */
const MODULE_TEXTS: Record<string, { title: string; description: string }> = {
  notifications: {
    title: "Notifications",
    description: "Sends and reads notifications.",
  },
  timers: { title: "Timers", description: "Sets and stops timers." },
  lists: { title: "Lists", description: "Keeps shopping and to-do lists." },
  email: { title: "Email", description: "Reads and drafts email." },
  clipboard: {
    title: "Clipboard",
    description: "Moves text between devices.",
  },
  live_information: {
    title: "Live information",
    description: "Searches the web and tells the weather.",
  },
};

function moduleOf(moduleName: string): AssistantModule {
  const texts = MODULE_TEXTS[moduleName];
  return {
    moduleName,
    title: texts?.title ?? moduleName,
    description: texts?.description ?? "",
  };
}

const MODULES: AssistantModule[] = Object.keys(MODULE_TEXTS).map(moduleOf);

const sameIds = (one: string[], other: string[]) =>
  [...one].sort().join("\n") === [...other].sort().join("\n");

/** True when both say the same owner. */
export function sameOwner(
  one: AssistantOwnerChoice,
  other: AssistantOwnerChoice,
) {
  if (one.kind === "household") return other.kind === "household";
  return other.kind === "person" && other.personId === one.personId;
}

/** True when both say the same devices. */
export function sameDevices(one: DevicesChoice, other: DevicesChoice) {
  if (one.kind === "all") return other.kind === "all";
  return other.kind === "chosen" && sameIds(one.deviceIds, other.deviceIds);
}

const ownerToWire = (owner: AssistantOwnerChoice): AssistantOwner =>
  owner.kind === "household"
    ? { type: "household" }
    : { type: "person", person: owner.personId };

const devicesToWire = (devices: DevicesChoice): DeviceChoice =>
  devices.kind === "all"
    ? { type: "all" }
    : { type: "chosen", devices: devices.deviceIds };

/** The draft the server takes. What the page does not edit stays as the record had it. */
function toDraft(
  assistant: NewAssistant,
  base: AssistantRecord | undefined,
): AssistantDraft {
  const wakePhrases: WakePhrase[] = assistant.wakePhrases.map((phrase) => ({
    spellings: [phrase, ...(assistant.otherSpellings[phrase] ?? [])],
  }));
  return {
    name: assistant.assistantName,
    language: assistant.language,
    // Only a household assistant can be a guest assistant; a person's own
    // assistant never is (decision 1536).
    serves_guests:
      assistant.owner.kind === "household"
        ? (base?.serves_guests ?? false)
        : false,
    owner: ownerToWire(assistant.owner),
    // A personal assistant answers only its owner until they share it, so a
    // change of owner kind starts from that kind's own default.
    shared_with_household:
      base && base.owner.type === assistant.owner.kind
        ? base.shared_with_household
        : assistant.owner.kind === "household",
    ...(assistant.personality === ""
      ? {}
      : { personality: assistant.personality }),
    ...(assistant.wayOfTalking.trim() === ""
      ? {}
      : { way_of_talking: assistant.wayOfTalking.trim() }),
    provider_name: assistant.providerName ?? "",
    model_name: assistant.modelName,
    modules: { type: "named", module_names: assistant.moduleNames },
    wake_phrases: wakePhrases,
    ...(assistant.voice === null ? {} : { voice_id: assistant.voice }),
    ...(assistant.figure === ""
      ? {}
      : {
          figure: {
            figure_id: assistant.figure,
            choices: assistant.figureChoices,
          },
        }),
    devices: devicesToWire(assistant.devices),
    // Left out, the server keeps what it has.
    ...(assistant.strictnessPercent === null
      ? {}
      : { strictness_percent: assistant.strictnessPercent }),
    ...(assistant.elevenLabsVoice === null
      ? {}
      : { elevenlabs_voice: assistant.elevenLabsVoice }),
  };
}

function fromRecord(
  record: AssistantRecord,
  allModuleNames: string[],
): Assistant {
  return {
    assistantId: record.assistant,
    assistantName: record.name,
    wakePhrases: record.wake_phrases.flatMap((phrase) =>
      phrase.spellings[0] === undefined ? [] : [phrase.spellings[0]],
    ),
    otherSpellings: Object.fromEntries(
      record.wake_phrases.flatMap(({ spellings: [phrase, ...others] }) =>
        phrase === undefined || others.length === 0 ? [] : [[phrase, others]],
      ),
    ),
    voice: record.voice_id ?? null,
    language: record.language,
    figure: record.figure?.figure_id ?? "",
    figureChoices: record.figure?.choices ?? {},
    personality: record.personality ?? "",
    wayOfTalking: record.way_of_talking ?? "",
    providerName:
      record.provider_name === ""
        ? null
        : (record.provider_name as ProviderName),
    modelName: record.model_name,
    moduleNames:
      record.modules.type === "all"
        ? allModuleNames
        : record.modules.module_names,
    owner:
      record.owner.type === "household"
        ? { kind: "household" }
        : { kind: "person", personId: record.owner.person },
    devices:
      record.devices.type === "all"
        ? { kind: "all" }
        : { kind: "chosen", deviceIds: record.devices.devices },
    strictnessPercent: record.strictness_percent ?? null,
    elevenLabsVoice: record.elevenlabs_voice ?? null,
  };
}

/**
 * The assistants on the real server, through the bridge. For a member, give
 * `ownPerson`: the server refuses `people.list` to a member, so the people an
 * assistant can belong to are the signed-in person alone.
 */
export function createServerAssistantsApi(
  bridge: Bridge,
  ownPerson?: string,
): AssistantsApi {
  // The last record seen for each assistant, for what the page does not edit.
  const lastSeen = new Map<string, AssistantRecord>();

  const moduleNames = async () => {
    const answer = await ask(bridge, "modules.list", {}, "modules.listed");
    return answer.modules.map((one) => one.module_name);
  };
  const keep = async (records: AssistantRecord[]) => {
    const all = await moduleNames();
    for (const record of records) lastSeen.set(record.assistant, record);
    return records.map((record) => fromRecord(record, all));
  };

  return {
    async list() {
      const answer = await ask(
        bridge,
        "assistants.list",
        {},
        "assistants.listed",
      );
      return keep(answer.assistants);
    },
    householdVoiceCompany: async () =>
      (await ask(bridge, "assistants.list", {}, "assistants.listed"))
        .household_voice_company,
    async modules() {
      return (await moduleNames()).map(moduleOf);
    },
    async people() {
      if (ownPerson !== undefined) {
        const own = await getOwnPerson(bridge, ownPerson);
        return [
          { personId: own.person, personName: own.name, email: own.email },
        ];
      }
      const answer = await ask(bridge, "people.list", {}, "people.listed");
      return answer.people.map((one) => ({
        personId: one.person,
        personName: one.name,
        email: one.email,
      }));
    },
    async devices() {
      const answer = await ask(bridge, "devices.list", {}, "devices.listed");
      return answer.devices
        .filter((one) => !one.revoked)
        .map((one) => ({ deviceId: one.device, deviceName: one.name }));
    },
    async add(assistant) {
      const answer = await ask(
        bridge,
        "assistants.create",
        { draft: toDraft(assistant, undefined) },
        "assistants.created",
      );
      // The assistant exists now. A failed module lookup must not look like a
      // failed save, or a retry would create it again.
      lastSeen.set(answer.assistant.assistant, answer.assistant);
      return fromRecord(answer.assistant, assistant.moduleNames);
    },
    async update(assistant) {
      const before = lastSeen.get(assistant.assistantId);
      const changed = await ask(
        bridge,
        "assistants.change",
        {
          assistant: assistant.assistantId,
          draft: toDraft(assistant, before),
        },
        "assistants.changed",
      );
      let record = changed.assistant;
      const moved =
        !before ||
        !sameOwner(fromRecord(before, []).owner, assistant.owner) ||
        !sameDevices(fromRecord(before, []).devices, assistant.devices);
      if (moved) {
        const assigned = await ask(
          bridge,
          "assistants.assign",
          {
            assistant: assistant.assistantId,
            owner: ownerToWire(assistant.owner),
            devices: devicesToWire(assistant.devices),
          },
          "assistants.changed",
        );
        record = assigned.assistant;
      }
      const [final] = await keep([record]);
      if (!final) throw new Error("The server did not return the assistant.");
      return final;
    },
    async assign(assistantId, owner, devices) {
      const answer = await ask(
        bridge,
        "assistants.assign",
        {
          assistant: assistantId,
          owner: ownerToWire(owner),
          devices: devicesToWire(devices),
        },
        "assistants.changed",
      );
      const [final] = await keep([answer.assistant]);
      if (!final) throw new Error("The server did not return the assistant.");
      return final;
    },
    async remove(assistantId) {
      await ask(
        bridge,
        "assistants.remove",
        { assistant: assistantId },
        "assistants.removed",
      );
      lastSeen.delete(assistantId);
    },
  };
}

/** A fake that keeps the assistants in memory, starting with the default "Heem". */
export function createFakeAssistantsApi(
  householdVoiceCompany?: string,
): AssistantsApi {
  let nextId = 2;
  const assistants: Assistant[] = [
    {
      assistantId: "assistant-1",
      assistantName: "Heem",
      wakePhrases: ["Hey Heem"],
      otherSpellings: {},
      voice: null,
      language: "en",
      figure: "butterfly",
      figureChoices: {},
      personality: "",
      wayOfTalking: "",
      providerName: "openrouter",
      modelName: "",
      moduleNames: MODULES.map((module) => module.moduleName),
      owner: { kind: "household" },
      devices: { kind: "all" },
      strictnessPercent: null,
      elevenLabsVoice: null,
    },
  ];
  const people: AssistantPerson[] = [
    { personId: "person-1", personName: "Alex", email: "alex@example.com" },
    { personId: "person-2", personName: "Sam", email: "sam@example.com" },
  ];
  const devices: AssistantDevice[] = [
    { deviceId: "device-1", deviceName: "Kitchen tablet" },
    { deviceId: "device-2", deviceName: "Living room speaker" },
  ];
  const copy = (assistant: Assistant): Assistant => ({
    ...assistant,
    wakePhrases: [...assistant.wakePhrases],
    otherSpellings: { ...assistant.otherSpellings },
    moduleNames: [...assistant.moduleNames],
    devices:
      assistant.devices.kind === "all"
        ? { kind: "all" }
        : { kind: "chosen", deviceIds: [...assistant.devices.deviceIds] },
  });
  const find = (assistantId: string) => {
    const index = assistants.findIndex(
      (one) => one.assistantId === assistantId,
    );
    if (index < 0) throw new Error(`No assistant ${assistantId}`);
    return index;
  };
  return {
    list: async () => assistants.map(copy),
    householdVoiceCompany: async () => householdVoiceCompany,
    modules: async () => MODULES.map((module) => ({ ...module })),
    people: async () => people.map((one) => ({ ...one })),
    devices: async () => devices.map((one) => ({ ...one })),
    async add(assistant) {
      const added = copy({ ...assistant, assistantId: `assistant-${nextId}` });
      nextId += 1;
      assistants.push(added);
      return copy(added);
    },
    async update(assistant) {
      assistants[find(assistant.assistantId)] = copy(assistant);
      return copy(assistant);
    },
    async assign(assistantId, owner, chosenDevices) {
      const index = find(assistantId);
      const current = assistants[index];
      if (!current) throw new Error(`No assistant ${assistantId}`);
      assistants[index] = copy({ ...current, owner, devices: chosenDevices });
      return copy(assistants[index]);
    },
    async remove(assistantId) {
      if (assistants.length <= 1) throw new Error(LAST_ASSISTANT);
      const index = assistants.findIndex(
        (one) => one.assistantId === assistantId,
      );
      if (index >= 0) assistants.splice(index, 1);
    },
  };
}
