import type {
  AdminRefused,
  Bridge,
  Envelope,
  LiveInformationTested,
  LiveInformationSettings as ServerSettings,
  TownSummary,
  TownsFound,
} from "@heem/bridge";
import { refusalLine } from "../member/memberCalls";
import type { LiveInformation, LiveInformationKind, Town } from "./features";

/** "the key is missing" as a sentence. */
export function sentenceOf(detail: string): string {
  const end = detail.endsWith(".") ? "" : ".";
  return `${detail.charAt(0).toUpperCase()}${detail.slice(1)}${end}`;
}

/** The answer's body. A refusal rejects with what the server says is wrong. */
export function bodyOf(answer: Envelope, expected: string): unknown {
  if (answer.type === expected) return answer.body;
  const { detail } = (answer.body ?? {}) as Partial<AdminRefused>;
  if (answer.type === "admin.refused" && detail) {
    throw new Error(sentenceOf(detail));
  }
  throw new Error(
    refusalLine(answer) ?? "The server did not answer as expected.",
  );
}

function townOf(town: TownSummary): Town {
  return {
    townId: town.town_id,
    townName: town.town_name,
    place: [town.region_code, town.country_code].filter(Boolean).join(", "),
  };
}

function settingsOf(body: unknown): LiveInformation {
  const settings = body as ServerSettings;
  return {
    searchAddress: settings.searxng_base_url ?? "",
    searchesPerDay: settings.searches_per_day_limit?.toString() ?? "",
    searchesToday: settings.searches_today_count,
    weatherService: settings.weather_service ?? "none",
    hasOpenweatherKey: settings.has_openweather_key,
    newOpenweatherKey: "",
    metNorwayContact: settings.met_norway_contact ?? "",
    town: settings.household_town ? townOf(settings.household_town) : null,
  };
}

/** The limit as a number, or null for none. Rejects what is not a number. */
function limitOf(typed: string): number | null {
  const text = typed.trim();
  if (text === "") return null;
  const limit = Number(text);
  if (!/^\d+$/.test(text) || limit < 1 || limit > 1_000_000) {
    throw new Error("The most searches a day is a number from 1.");
  }
  return limit;
}

/** The web search and the weather on the real server. */
export function createLiveInformation(bridge: Bridge) {
  const load = async (): Promise<LiveInformation> =>
    settingsOf(
      bodyOf(
        await bridge.request("live_information.settings_read", {}),
        "live_information.settings",
      ),
    );
  return {
    loadLiveInformation: load,
    /** Another admin's change of a field that was not edited here stays. */
    async saveLiveInformation(draft: LiveInformation, saved: LiveInformation) {
      const now = await load();
      const next = { ...now };
      const take = <Field extends keyof LiveInformation>(field: Field) => {
        if (JSON.stringify(draft[field]) !== JSON.stringify(saved[field])) {
          next[field] = draft[field];
        }
      };
      take("searchAddress");
      take("searchesPerDay");
      take("weatherService");
      take("metNorwayContact");
      take("town");
      const newKey = draft.newOpenweatherKey.trim();
      return settingsOf(
        bodyOf(
          await bridge.request("live_information.settings_write", {
            searxng_base_url: next.searchAddress.trim() || null,
            searches_per_day_limit: limitOf(next.searchesPerDay),
            weather_service:
              next.weatherService === "none" ? null : next.weatherService,
            ...(newKey ? { openweather_key: newKey } : {}),
            met_norway_contact: next.metNorwayContact.trim() || null,
            household_town_id: next.town?.townId ?? null,
          }),
          "live_information.settings",
        ),
      );
    },
    async testLiveInformation(kind: LiveInformationKind) {
      const tested = bodyOf(
        await bridge.request("live_information.test", { tested_kind: kind }),
        "live_information.tested",
      ) as LiveInformationTested;
      return { works: tested.works, line: sentenceOf(tested.detail) };
    },
    async findTowns(nameStart: string) {
      const found = bodyOf(
        await bridge.request("live_information.towns_find", {
          name_start: nameStart,
        }),
        "live_information.towns_found",
      ) as TownsFound;
      return found.towns.map(townOf);
    },
  };
}
