// The accent of the household tablet, behind an admin's code
// (docs/design/technical/clients/household-tablet.md).

import type { Bridge } from "@heem/bridge";
import {
  BackLink,
  Banner,
  LeaveSheetLayer,
  List,
  PageHead,
  SaveBar,
  SaveDock,
  Surface,
  saveRoom,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import type { FollowedAccent } from "../accent/useShownAccent";
import { AccentRow } from "../settings/AccentRow";
import { DraftAccentPage } from "../settings/DraftAccentPage";
import { SettingNotices } from "../settings/SettingNotices";
import {
  followHousehold,
  type SettingsStore,
  type SettingValue,
} from "../settings/store";
import { useSettingsDraft } from "../settings/useSettingsDraft";
import { deviceForm } from "../setup/device-form";
import { AdminCodeSheet } from "./AdminCodeSheet";
import { adminWords } from "./adminWords";
import { useAdminCodeCheck } from "./useAdminCodeCheck";

/** What the tablet's accent needs: where it is saved, and what it follows. */
export type TabletAccent = { store: SettingsStore } & FollowedAccent;

function savedAccentOf(
  saved: ReturnType<typeof useSettingsDraft>["saved"],
): SettingValue {
  return (
    saved.find((setting) => setting.setting_key === "accent")?.value ??
    followHousehold
  );
}

/** The row "Accent" of the tablet's settings. */
export function TabletAccentRow({
  accent,
  active,
  onOpen,
}: {
  accent: TabletAccent;
  /** False while the accent's page covers the row: it reads again after. */
  active: boolean;
  onOpen: () => void;
}) {
  const settings = useSettingsDraft(accent.store, undefined, active);
  const { notSaved, dismissOne } = settings;
  // The page handles its own denial: it must not show here after Back.
  useEffect(() => {
    if (active) return;
    if (notSaved.some((entry) => entry.change.setting_key === "accent"))
      dismissOne("accent");
  }, [active, notSaved, dismissOne]);
  if (settings.loading) return null;
  return (
    <>
      {/* A save still kept when the page closed. Only denials: "Use mine" of a
          refusal would put a draft in the row, which has no Save bar. */}
      {active ? (
        <SettingNotices
          settings={{
            ...settings,
            notSaved: notSaved.filter((entry) => entry.kind === "denied"),
          }}
        />
      ) : null}
      <Surface className="overflow-hidden">
        <List>
          <AccentRow
            value={savedAccentOf(settings.saved)}
            householdAccent={accent.householdAccent}
            changed={false}
            onClick={onOpen}
          />
        </List>
      </Surface>
    </>
  );
}

/**
 * The accent's page. The server takes the tablet's own accent only shortly
 * after an admin's code: a save it denies asks for a code again, and then
 * saves by itself.
 */
export function TabletAccentPage({
  bridge,
  signedIn,
  accent,
  onAdminSheetOpenChange,
  onConfirmed,
  onClose,
}: {
  bridge: Bridge;
  signedIn: boolean;
  accent: TabletAccent;
  onAdminSheetOpenChange?: (open: boolean) => void;
  /** Told when a code is accepted here, with how long it holds. */
  onConfirmed: (seconds: number) => void;
  onClose: () => void;
}) {
  const settings = useSettingsDraft(accent.store);
  const check = useAdminCodeCheck(bridge, signedIn);
  const [leaveAsking, setLeaveAsking] = useState(false);
  const [codeAsking, setCodeAsking] = useState(false);
  const [leaveAfterSave, setLeaveAfterSave] = useState(false);
  // Whether the last Save was to leave: the save after a code does the same.
  const leaveWanted = useRef(false);
  const [unreachable, setUnreachable] = useState(false);
  // Raised by Discard, so the accent's page starts again from what is saved.
  const [discards, setDiscards] = useState(0);

  const save = async (leave: boolean) => {
    leaveWanted.current = leave;
    // Nothing is sent: a kept change would go later without a confirmation.
    if (!signedIn) {
      setUnreachable(true);
      return;
    }
    setUnreachable(false);
    if (await settings.save()) setLeaveAfterSave(leave);
  };
  const latestSave = useRef(save);
  latestSave.current = save;

  // No confirmation holds any more: the value goes back in the draft.
  const denied = settings.notSaved.find((entry) => entry.kind === "denied");
  const { draft, change, dismissOne } = settings;
  useEffect(() => {
    if (!denied) return;
    dismissOne("accent");
    if (!("accent" in draft)) change("accent", denied.change.value);
    setCodeAsking(true);
  }, [denied, draft, change, dismissOne]);

  // After a Save from the leave sheet: leave only once the server took the
  // value. While the core only keeps it, the page waits: it can still be denied.
  useEffect(() => {
    if (!leaveAfterSave || settings.saving || codeAsking || denied) return;
    if (settings.waiting.includes("accent")) return;
    setLeaveAfterSave(false);
    if (settings.notSaved.length === 0 && !settings.hasUnsavedChanges)
      onClose();
  }, [
    leaveAfterSave,
    settings.saving,
    settings.waiting,
    settings.notSaved,
    settings.hasUnsavedChanges,
    codeAsking,
    denied,
    onClose,
  ]);

  useEffect(() => {
    if (!codeAsking) return;
    onAdminSheetOpenChange?.(true);
    return () => onAdminSheetOpenChange?.(false);
  }, [codeAsking, onAdminSheetOpenChange]);

  const back = () => {
    if (settings.saving) return;
    if (settings.hasUnsavedChanges) setLeaveAsking(true);
    else onClose();
  };

  return (
    <div className="relative flex h-dvh w-full flex-col">
      <div
        className={`flex min-h-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
          settings.changeCount > 0 ? saveRoom : ""
        }`}
      >
        <BackLink className="self-start" onClick={back}>
          Settings
        </BackLink>
        <PageHead title="Accent" sentence="Only this device." />
        {settings.loadError ? (
          <Banner kind="error">The settings could not be loaded.</Banner>
        ) : null}
        {unreachable && !signedIn && settings.hasUnsavedChanges ? (
          <Banner kind="error">{adminWords.unreachable}</Banner>
        ) : null}
        {/* A denial asks for a code instead of showing a notice. */}
        <SettingNotices
          settings={{
            ...settings,
            notSaved: settings.notSaved.filter(
              (entry) => entry.kind !== "denied",
            ),
          }}
        />
        {settings.loading || settings.loadError ? null : (
          <DraftAccentPage
            key={discards}
            device={deviceForm()}
            // A household computer is called that (decision 2185).
            previewTitle={
              deviceForm() === "desktop" ? "This computer" : undefined
            }
            followed={accent}
            value={settings.draft.accent ?? savedAccentOf(settings.saved)}
            changed={"accent" in settings.draft}
            onChange={(next) => settings.change("accent", next)}
          />
        )}
      </div>
      <SaveDock>
        <SaveBar
          changeCount={settings.changeCount}
          saving={settings.saving}
          onSave={() => void save(false)}
          onDiscard={() => {
            settings.discard();
            setDiscards((count) => count + 1);
          }}
        />
      </SaveDock>
      <LeaveSheetLayer
        open={leaveAsking}
        changes={["Accent"]}
        onSave={() => {
          setLeaveAsking(false);
          void save(true);
        }}
        onDiscard={() => {
          setLeaveAsking(false);
          onClose();
        }}
        onStay={() => setLeaveAsking(false)}
      />
      <AdminCodeSheet
        className="fixed!"
        open={codeAsking}
        title={adminWords.sheetTitle}
        note={adminWords.confirmAgainNothingSaved}
        confirmLabel={adminWords.confirm}
        requestCode={check.requestCode}
        checkCode={async (code) => {
          const answer = await check.checkCode(code);
          if ("problem" in answer) return answer;
          const seconds = answer.validForSeconds;
          return {
            accept: () => {
              onConfirmed(seconds);
              void latestSave.current(leaveWanted.current);
            },
          };
        }}
        onClose={() => {
          setCodeAsking(false);
          // Cancelled: stay. An accepted code saves and sets this again.
          setLeaveAfterSave(false);
        }}
      />
    </div>
  );
}
