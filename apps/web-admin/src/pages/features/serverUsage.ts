import type {
  Bridge,
  ServiceUsage,
  UsageLimitsState,
  UsageLimitsSettingsWrite as Write,
} from "@heem/bridge";
import type { UsageNow, UsageSettings } from "./features";
import { bodyOf } from "./serverLiveInformation";

/** The services that tell only what is left, and the field with their warning. */
const BALANCES = [
  { service: "cartesia", field: "warnBelowCartesia" },
  { service: "deepgram", field: "warnBelowDeepgram" },
] as const;

function nowOf(body: unknown): UsageNow {
  const state = body as UsageLimitsState;
  const warnBelow = (service: ServiceUsage["service_name"]) =>
    state.balance_warnings
      .find((one) => one.service_name === service)
      ?.warn_below_amount.toString() ?? "";
  return {
    services: state.services,
    isAsking: state.is_asking,
    settings: {
      warnAtPercent: state.warn_at_percent?.toString() ?? "",
      warnBelowCartesia: warnBelow("cartesia"),
      warnBelowDeepgram: warnBelow("deepgram"),
      hasCartesiaAdminKey: state.has_cartesia_admin_key,
      newCartesiaAdminKey: "",
    },
  };
}

/** The percentage as a number, or null for none. Rejects what is not one. */
function percentOf(typed: string): number | null {
  const text = typed.trim().replace(/\s*%$/, "");
  if (text === "") return null;
  const percent = Number(text);
  if (!/^\d+$/.test(text) || percent < 1 || percent > 99) {
    throw new Error("The warning comes at a percentage from 1 to 99.");
  }
  return percent;
}

/** An amount as a number, or null for none. Rejects what is not one. */
function amountOf(typed: string): number | null {
  const plain = typed.trim().replace(/^\$\s*/, "");
  // "100,000" is a hundred thousand; "2,50" is two and a half.
  const text = /^\d{1,3}(,\d{3})+$/.test(plain)
    ? plain.replaceAll(",", "")
    : plain.replace(",", ".");
  if (text === "") return null;
  const amount = Number(text);
  if (!/^\d+(\.\d+)?$/.test(text) || amount <= 0) {
    throw new Error("The amount to warn below is a number above 0.");
  }
  return amount;
}

/** The usage limits on the real server. */
export function createUsage(bridge: Bridge) {
  const load = async (): Promise<UsageNow> =>
    nowOf(
      bodyOf(
        await bridge.request("usage_limits.read", {}),
        "usage_limits.state",
      ),
    );
  return {
    loadUsage: load,
    /** Another admin's change of a field that was not edited here stays. */
    async saveUsage(
      draft: UsageSettings,
      saved: UsageSettings,
    ): Promise<UsageNow> {
      const next = { ...(await load()).settings };
      for (const field of [
        "warnAtPercent",
        "warnBelowCartesia",
        "warnBelowDeepgram",
      ] as const) {
        if (draft[field] !== saved[field]) next[field] = draft[field];
      }
      const newKey = draft.newCartesiaAdminKey.trim();
      const write: Write = {
        warn_at_percent: percentOf(next.warnAtPercent),
        balance_warnings: BALANCES.flatMap(({ service, field }) => {
          const amount = amountOf(next[field]);
          return amount === null
            ? []
            : [{ service_name: service, warn_below_amount: amount }];
        }),
        ...(newKey ? { cartesia_admin_key: newKey } : {}),
      };
      return nowOf(
        bodyOf(
          await bridge.request("usage_limits.settings_write", write),
          "usage_limits.state",
        ),
      );
    },
  };
}
