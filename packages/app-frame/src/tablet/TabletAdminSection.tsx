import type { Bridge } from "@heem/bridge";
import { usePlatform } from "../platform/PlatformProvider";
import { deviceForm } from "../setup/device-form";
import {
  type AdminConfirmation,
  AdminDangerSection,
  type HouseholdReset,
} from "./AdminDangerSection";
import { type TabletAccent, TabletAccentRow } from "./TabletAccentPage";

export type { AdminConfirmation } from "./AdminDangerSection";

/** What the tablet's "Reset this app" and "Sign out" need. */
export type TabletReset = HouseholdReset;

/**
 * The end of the tablet's settings. The row "Accent" is always first: with a
 * confirmation it opens its page, without one it asks for an admin's code and
 * then opens it. Below it are the dangerous actions, for an admin.
 */
export function TabletAdminSection({
  bridge,
  reset,
  onSheetOpenChange,
  accent,
  accentPageOpen,
  onOpenAccent,
  confirmation,
  onConfirmationChange,
}: {
  bridge: Bridge;
  reset: TabletReset;
  /** Held by the settings: a code on the accent's page renews it too. */
  confirmation: AdminConfirmation | undefined;
  onConfirmationChange: (next: AdminConfirmation | undefined) => void;
  accent: TabletAccent;
  accentPageOpen: boolean;
  onOpenAccent: () => void;
  /** Told when the sheet opens and closes, also when the settings close. */
  onSheetOpenChange?: (open: boolean) => void;
}) {
  const isWebApp = usePlatform().registrationForm() === "web_app";
  return (
    <AdminDangerSection
      bridge={bridge}
      reset={reset}
      // A web app has words of its own for what did not work.
      form={isWebApp ? "web_app" : deviceForm()}
      onSheetOpenChange={onSheetOpenChange}
      confirmation={confirmation}
      onConfirmationChange={onConfirmationChange}
      isCovered={accentPageOpen}
      rowsBefore={(afterConfirmation) => (
        <TabletAccentRow
          accent={accent}
          active={!accentPageOpen}
          onOpen={() => afterConfirmation(onOpenAccent)}
        />
      )}
    />
  );
}
