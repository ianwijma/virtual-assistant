import { expect, test } from "vitest";
import {
  type Destination,
  destinationsFor,
  landingFor,
  MEMBER_DESTINATIONS,
} from "./destinations";
import { refusalLine } from "./memberCalls";
import {
  changedSettings,
  OWN_SETTING_DEFAULTS,
  ownSettingsOf,
  savedAfterWrite,
} from "./ownSettings";

const admin = [
  "People",
  "Assistants",
  "Devices",
  "AI providers",
  "Speech",
  "Feedback",
].map((name) => ({ name }) as Destination);

test("a member sees only their own destinations and lands on their profile", () => {
  expect(destinationsFor("member", admin).map((one) => one.name)).toEqual([
    "Profile",
    "About you",
    "Assistants",
    "Devices",
    "Settings",
    "Help",
  ]);
  expect(destinationsFor("admin", admin)).toBe(admin);
  expect(landingFor("member")).toBe("Profile");
  expect(landingFor("admin")).toBe("People");
  expect(MEMBER_DESTINATIONS.map((one) => one.name)).not.toContain("People");
});

test("own settings send only what changed, and a refusal reads as an error line", () => {
  const saved = ownSettingsOf([
    { setting_key: "approval_reminder_on_silence", value: false },
    { setting_key: "quiet_hours", value: [] },
  ]);
  expect(saved).toEqual({
    ...OWN_SETTING_DEFAULTS,
    approval_reminder_on_silence: false,
  });
  expect(
    changedSettings(saved, {
      ...saved,
      notification_main_action: "acknowledge",
    }),
  ).toEqual([
    { setting_key: "notification_main_action", value: "acknowledge" },
  ]);

  expect(
    refusalLine({
      type: "permission.denied",
      id: 2,
      re: 1,
      body: { reason: "only an admin may list people" },
    }),
  ).toBe("The server refused this: only an admin may list people");
  expect(
    refusalLine({ type: "settings.written", id: 3, body: {} }),
  ).toBeUndefined();
});

test("a partial save keeps only the refused keys as changes", () => {
  const draft = {
    ...OWN_SETTING_DEFAULTS,
    chat_history_advanced_mode: true,
    notification_main_action: "acknowledge" as const,
  };
  const saved = savedAfterWrite(OWN_SETTING_DEFAULTS, draft, [
    "notification_main_action",
  ]);
  expect(saved.chat_history_advanced_mode).toBe(true);
  expect(changedSettings(saved, draft)).toEqual([
    { setting_key: "notification_main_action", value: "acknowledge" },
  ]);
});
