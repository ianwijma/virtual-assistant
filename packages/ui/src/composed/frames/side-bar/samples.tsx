import {
  Bell,
  ChatCircle,
  Clipboard,
  ClockCounterClockwise,
  DeviceTablet,
  Devices,
  Gear,
  House,
  Images,
  ListBullets,
  ListChecks,
  Microphone,
  Palette,
  Sparkle,
  Timer,
  Users,
} from "@heem/assets/icons";
import type { ReactNode } from "react";
import { Icon, IconBox, IconSymbol } from "../../../core/icon/Icon";
import { EmptyLine, Label, Path } from "../../../core/label/Label";
import { Setting } from "../../../core/toggle/Setting";
import { Toggle } from "../../../core/toggle/Toggle";
import { Backdrop, Surface } from "../../../core/surface/Surface";
import { Viewport } from "../story/Viewport";
import type { SideBarEntry, SideBarGroup, SideBarPerson } from "./SideBar";

// Story-only parts for the side bar and list column pages. Not part of the library.

/** A stage as the approved pages draw it: the backdrop, padded. */
export function Stage({ children }: { children: ReactNode }) {
  return (
    <Backdrop className="rounded-[20px] px-[20px] pt-4 pb-[20px]">
      {children}
    </Backdrop>
  );
}

/** Specimens side by side, as `.opts`. */
export function Opts({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-start gap-4">{children}</div>;
}

/** A section of the whole page: its h2 as a small heading, then its drawing. */
export function Section({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="flex min-w-[0] flex-col gap-2">
      <h2 className="type-body-strong m-[0]">{title}</h2>
      {children}
    </section>
  );
}

/** The page-wide column the whole page is drawn on. */
export function PageColumn({ children }: { children: ReactNode }) {
  return (
    <div className="flex w-[880px] max-w-full flex-col gap-[28px]">
      {children}
    </div>
  );
}

/** A column, as high as the page draws it. */
export function Frame({
  height,
  children,
}: {
  height: number;
  children: ReactNode;
}) {
  return (
    <div className="flex" style={{ height }}>
      {children}
    </div>
  );
}

/** The three-column and two-column slices: a framed screen with its columns side by side. */
export function Slice({
  width,
  height = 500,
  children,
}: {
  width: number | string;
  height?: number;
  children: ReactNode;
}) {
  return (
    <Viewport
      width={width}
      height={height}
      className="flex items-stretch gap-2 p-2"
    >
      {children}
    </Viewport>
  );
}

function entry(
  id: string,
  label: string,
  icon: SideBarEntry["icon"],
): SideBarEntry {
  return { id, label, icon };
}

/** Changes to entries by id, such as a count or a pointer state. */
export type Patch = Record<string, Partial<SideBarEntry>>;

function patched(groups: SideBarGroup[], patch: Patch): SideBarGroup[] {
  return groups.map((group) => ({
    ...group,
    entries: group.entries.map((one) => ({ ...one, ...patch[one.id] })),
  }));
}

/** The admin panel's destinations. */
export function adminGroups(patch: Patch = {}): SideBarGroup[] {
  return patched(
    [
      {
        id: "household",
        label: "Household",
        entries: [
          entry("devices", "Devices", Devices),
          entry("assistants", "Assistants", Sparkle),
          entry("people", "People", Users),
          entry("accents", "Accents", Palette),
        ],
      },
      {
        id: "system",
        label: "System",
        entries: [
          entry("speech", "Speech", Microphone),
          entry("wallpapers", "Wallpapers", Images),
          entry("activity", "Activity log", ListChecks),
        ],
      },
    ],
    patch,
  );
}

/** The app's areas: the person's four, then the rest. */
export function appGroups(patch: Patch = {}): SideBarGroup[] {
  return patched(
    [
      {
        id: "four",
        label: "Your four",
        editLabel: "Change the four",
        onEdit: () => {},
        lineAfter: true,
        entries: [
          entry("overview", "Overview", House),
          entry("juno", "Juno", Sparkle),
          entry("timeline", "Timeline", ClockCounterClockwise),
          entry("chat", "Chat", ChatCircle),
        ],
      },
      {
        id: "all",
        label: "All areas",
        entries: [
          entry("lists", "Lists", ListBullets),
          entry("clipboard", "Clipboard", Clipboard),
          entry("timers", "Timers", Timer),
          entry("alerts", "Alerts", Bell),
          entry("settings", "Settings", Gear),
        ],
      },
    ],
    patch,
  );
}

export const adminPerson: SideBarPerson = {
  name: "Alex",
  initial: "A",
  role: "Admin",
  accent: "tide",
};

export const appPerson: SideBarPerson = {
  name: "Maya",
  initial: "M",
  accent: "ember",
};

/** The page of the chosen item, drawn from core parts until the page head and settings group land. */
export function DevicePage() {
  return (
    <Surface className="flex min-w-[0] flex-1 flex-col gap-3 overflow-hidden p-4">
      <div className="flex items-center gap-3">
        <IconBox large>
          <Icon icon={DeviceTablet} />
        </IconBox>
        <div className="flex min-w-[0] flex-col gap-1">
          <Path parts={["Devices", "Kitchen tablet"]} />
          <h2 className="type-title m-[0]">Kitchen tablet</h2>
          <p className="type-label m-[0] text-text-2">
            How this tablet listens and what it shows when idle.
          </p>
        </div>
      </div>
      <div className="flex flex-col">
        <Label>Listening</Label>
        <Surface level={2}>
          <Setting
            title="Listen for the wake word"
            description="Juno answers to “Hey Juno”."
          >
            <Toggle aria-label="Listen for the wake word" defaultChecked />
          </Setting>
          <Setting title="Dim the screen at night">
            <Toggle aria-label="Dim the screen at night" />
          </Setting>
        </Surface>
      </div>
    </Surface>
  );
}

/** The third column before an item is chosen: a short summary of the destination. */
export function QuietColumn() {
  return (
    <Surface className="flex min-w-[0] flex-1 flex-col items-center justify-center gap-2 p-6 text-center">
      <IconSymbol>
        <Icon icon={Devices} />
      </IconSymbol>
      <span className="type-heading">Devices</span>
      <EmptyLine className="max-w-[32ch] p-[0px]!">
        3 devices. 1 is waiting for approval.
      </EmptyLine>
    </Surface>
  );
}
