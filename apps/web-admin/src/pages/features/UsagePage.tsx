import type { ServiceUsage, UsageLimit, UsageUnit } from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import {
  Banner,
  Bar,
  EmptyLine,
  Field,
  Link,
  SettingsGroup,
  SettingsLine,
  Surface,
} from "@heem/ui";
import { useCallback, useEffect, useState } from "react";
import { FeaturePage, type PageProps, type ViewProps } from "./FeaturePage";
import type {
  FeaturesInterface,
  UsageNow,
  UsageService,
  UsageSettings,
} from "./features";
import { useDraft } from "./useDraft";

/** How often the page looks again while the services are being asked. */
export const LOOK_AGAIN_MS = 2000;

const CARTESIA_ADMIN_KEYS = "https://play.cartesia.ai/keys/admin";

const TITLES: Record<UsageService, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  openrouter: "OpenRouter",
  elevenlabs: "ElevenLabs",
  cartesia: "Cartesia",
  deepgram: "Deepgram",
};

const whole = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
const money = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
});

function counted(amount: number, unit: UsageUnit): string {
  return unit === "dollars" ? money.format(amount) : whole.format(amount);
}

/** "86% used", "62,300 of 100,000" or "$41.20". */
function amountWords({ amount }: UsageLimit): string {
  switch (amount.type) {
    case "percent":
      // Rounded down, so that 99.6 does not read as reached.
      return `${Math.floor(amount.used_percent)}% used`;
    case "out_of":
      return `${counted(amount.used_amount, amount.unit)} of ${counted(amount.limit_amount, amount.unit)}`;
    case "left":
      return counted(amount.left_amount, amount.unit);
  }
}

/** The length of the bar. None: the service does not say out of how much. */
function percentUsed({ amount }: UsageLimit): number | undefined {
  if (amount.type === "left") return undefined;
  const percent =
    amount.type === "percent"
      ? amount.used_percent
      : amount.limit_amount > 0
        ? (amount.used_amount / amount.limit_amount) * 100
        : 100;
  return Math.min(100, Math.max(0, percent));
}

const hourAndMinute: Intl.DateTimeFormatOptions = {
  hour: "2-digit",
  minute: "2-digit",
};

/** "today at 16:00", "on Friday at 09:00" or "on 14 January". */
export function whenWords(at: number, now: number): string {
  const [day, today] = [new Date(at), new Date(now)];
  const time = day.toLocaleTimeString("en-GB", hourAndMinute);
  if (day.toDateString() === today.toDateString()) return `today at ${time}`;
  if (Math.abs(at - now) < 6 * 24 * 60 * 60 * 1000) {
    const name = day.toLocaleDateString("en-GB", { weekday: "long" });
    return `on ${name} at ${time}`;
  }
  return `on ${day.toLocaleDateString("en-GB", { day: "numeric", month: "long" })}`;
}

function LimitLine({ limit, now }: { limit: UsageLimit; now: number }) {
  const percent = percentUsed(limit);
  return (
    <SettingsLine>
      <div className="flex items-baseline gap-3">
        <span className="type-body min-w-0 flex-1">{limit.limit_name}</span>
        <span className="type-body-strong">{amountWords(limit)}</span>
      </div>
      {percent === undefined ? null : (
        <Bar value={percent} label={limit.limit_name} />
      )}
      {limit.starts_again_at === null ? null : (
        <span className="type-label text-text-2">
          Starts again {whenWords(limit.starts_again_at, now)}
        </span>
      )}
    </SettingsLine>
  );
}

/** What stands under the limits: why there are none, or how old they are. */
function NoteLine({ usage, now }: { usage: ServiceUsage; now: number }) {
  if (usage.problem === null) return null;
  const isOld = usage.limits.length > 0 && usage.told_at !== null;
  return (
    <SettingsLine>
      <span className="type-label text-text-2">
        {usage.problem}
        {isOld ? ` This was told ${whenWords(usage.told_at ?? 0, now)}.` : ""}
      </span>
    </SettingsLine>
  );
}

/** The limits of every service, and when the admins are warned. */
export function UsageView({
  draft,
  onChange,
  saved,
  services,
  isAsking,
  keyLost,
  now,
}: ViewProps<UsageSettings> & {
  saved: UsageSettings;
  services: ServiceUsage[];
  isAsking: boolean;
  /** A key was typed before the browser loaded the page again. */
  keyLost?: boolean;
  now: number;
}) {
  const set = (change: Partial<UsageSettings>) =>
    onChange({ ...draft, ...change });
  const changed = (field: keyof UsageSettings) => draft[field] !== saved[field];
  const warnBelow = (
    field: "warnBelowCartesia" | "warnBelowDeepgram",
    hint: string,
  ) => (
    <Field
      label="Warn below"
      inputMode="decimal"
      autoComplete="off"
      placeholder="No warning"
      hint={hint}
      changed={changed(field)}
      value={draft[field]}
      onValueChange={(typed) => set({ [field]: typed })}
    />
  );
  return (
    <>
      {services.length === 0 ? (
        <Surface>
          <EmptyLine>
            {isAsking
              ? "Asking the services."
              : "No service is set up that has a limit."}
          </EmptyLine>
        </Surface>
      ) : null}
      {services.map((usage) => (
        <SettingsGroup
          key={usage.service_name}
          heading={TITLES[usage.service_name]}
        >
          {usage.limits.map((limit) => (
            <LimitLine key={limit.limit_key} limit={limit} now={now} />
          ))}
          <NoteLine usage={usage} now={now} />
          {usage.service_name === "deepgram" ? (
            <SettingsLine>
              {warnBelow(
                "warnBelowDeepgram",
                "In dollars. Deepgram tells only what is left.",
              )}
            </SettingsLine>
          ) : null}
          {usage.service_name === "cartesia" ? (
            <SettingsLine>
              <Field
                label="Admin key"
                type="password"
                autoComplete="off"
                placeholder={
                  draft.hasCartesiaAdminKey ? "A key is stored" : "Optional"
                }
                hint={
                  <>
                    Make one at{" "}
                    <Link
                      href={CARTESIA_ADMIN_KEYS}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      Cartesia
                    </Link>
                    . Heem only reads what is left with it.
                  </>
                }
                message={keyLost ? "Enter the admin key again." : undefined}
                changed={changed("newCartesiaAdminKey")}
                value={draft.newCartesiaAdminKey}
                onValueChange={(newCartesiaAdminKey) =>
                  set({ newCartesiaAdminKey })
                }
              />
              {draft.hasCartesiaAdminKey
                ? warnBelow(
                    "warnBelowCartesia",
                    "In credits. Cartesia tells only what is left.",
                  )
                : null}
            </SettingsLine>
          ) : null}
        </SettingsGroup>
      ))}
      <SettingsGroup
        heading="Warnings"
        sentence="Every admin gets a notification when a limit comes near, and when it is reached."
      >
        <SettingsLine>
          <Field
            label="Warn at"
            inputMode="numeric"
            autoComplete="off"
            placeholder="Only when it is reached"
            hint="In percent. Empty: only when a limit is reached."
            changed={changed("warnAtPercent")}
            value={draft.warnAtPercent}
            onValueChange={(warnAtPercent) => set({ warnAtPercent })}
          />
        </SettingsLine>
      </SettingsGroup>
    </>
  );
}

export function UsagePage(props: PageProps<FeaturesInterface>) {
  const { features, onUnsavedChanges } = props;
  const [usage, setUsage] = useState<Omit<UsageNow, "settings">>();
  const [lookProblem, setLookProblem] = useState("");
  /** Shows what the server knows, and gives what can be changed. */
  const show = useCallback((next: UsageNow): UsageSettings => {
    setUsage(next);
    setLookProblem("");
    return next.settings;
  }, []);
  const state = useDraft<UsageSettings>(
    async () => show(await features.loadUsage()),
    async (draft, saved) => show(await features.saveUsage(draft, saved)),
    "",
    "features/usage",
    // Another admin's change of another field is not taken away.
    true,
  );
  // The server asks the services in the background: look again until it is done.
  // What is typed meanwhile stays.
  useEffect(() => {
    if (!usage?.isAsking) return;
    let current = true;
    const timer = setTimeout(() => {
      askInBackground(() => features.loadUsage()).then(
        (next) => {
          if (current) show(next);
        },
        (error: unknown) => {
          if (current) {
            setLookProblem(
              error instanceof Error ? error.message : "Something went wrong.",
            );
          }
        },
      );
    }, LOOK_AGAIN_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [usage, features, show]);
  return (
    <FeaturePage
      path={["Usage"]}
      title="Usage"
      sentence="How much of each service is used, as the service tells it."
      state={state}
      onUnsavedChanges={onUnsavedChanges}
    >
      {(draft, onChange) => (
        <>
          {lookProblem ? <Banner kind="error">{lookProblem}</Banner> : null}
          <UsageView
            draft={draft}
            onChange={onChange}
            saved={state.saved ?? draft}
            services={usage?.services ?? []}
            isAsking={usage?.isAsking ?? false}
            keyLost={state.secretLost}
            now={Date.now()}
          />
        </>
      )}
    </FeaturePage>
  );
}
