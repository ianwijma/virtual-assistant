import {
  Banner,
  Choice,
  PageHead,
  RadioGroup,
  Setting,
  SettingsGroup,
  saveRoom,
  Toggle,
} from "@heem/ui";
import type { ReactNode } from "react";
import type { AssistantWindowSettings } from "../assistantWindow/assistantWindowSettings";
import type { AssistantWindowDraft } from "../assistantWindow/useAssistantWindowSettings";

type Switch = Exclude<keyof AssistantWindowSettings, "closing">;

/** The page of the group "Assistant window". */
export function AssistantWindowPage({
  draft,
  notices,
  changeCount = draft.changeCount,
}: {
  draft: AssistantWindowDraft;
  /** What a save of the device's settings left behind. */
  notices?: ReactNode;
  /** The unsaved changes the Save bar counts. */
  changeCount?: number;
}) {
  const { shown } = draft;
  if (!shown) return null;
  const row = (key: Switch, title: string, description?: string) => (
    <Setting
      title={title}
      description={description}
      changed={draft.changed(key)}
    >
      <Toggle
        aria-label={title}
        checked={shown[key]}
        onCheckedChange={(on) => draft.change({ [key]: on })}
      />
    </Setting>
  );
  return (
    <div
      className={`flex min-h-[0] flex-1 flex-col gap-6 overflow-y-auto p-6 ${
        changeCount > 0 ? saveRoom : ""
      }`}
    >
      <PageHead title="Assistant window" sentence="Only this computer." />
      {notices}
      {draft.failed ? (
        <Banner kind="error">Your changes were not saved. Try again.</Banner>
      ) : null}
      <SettingsGroup heading="When you close the window during a conversation">
        <RadioGroup
          aria-label="When you close the window during a conversation"
          value={shown.closing}
          onValueChange={(closing) =>
            draft.change({
              closing: closing as AssistantWindowSettings["closing"],
            })
          }
        >
          <Choice
            value="bar"
            title="Show the bar"
            description="The conversation goes on in a small bar."
          />
          <Choice
            value="goes_on"
            title="Close, and keep talking"
            description="No window. The conversation goes on until you end it."
          />
          <Choice
            value="ends"
            title="End the conversation"
            description="Closing the window hangs up."
          />
        </RadioGroup>
      </SettingsGroup>
      <SettingsGroup heading="Stay on top of other windows">
        {row("barOnTop", "The bar")}
        {row("smallOnTop", "The small window")}
        {row("largeOnTop", "The large window")}
      </SettingsGroup>
      <SettingsGroup heading="More">
        {row(
          "wordsInBar",
          "Words in the bar",
          "Show what the assistant says in the bar.",
        )}
        {row(
          "startsAtLogin",
          "Start Heem when you log in",
          "In the tray, without a window.",
        )}
      </SettingsGroup>
    </div>
  );
}
