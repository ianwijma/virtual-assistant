import type { Bridge } from "@heem/bridge";
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { openAssistantWindow } from "../assistantWindow/assistantWindow";
import { windowPeer } from "../chat/windowPeer";
import { useWindowPlayback } from "../media/useWindowPlayback";
import { useTimersInSight } from "../notifications/cardWindow";
import { openAdminPanel } from "../phone";
import { type AreaRequest, DesktopScreens } from "../screens";

// The assistant's own window owns the conversation: a chat here is its mirror.
const assistantWindow = {
  open: openAssistantWindow,
  peer: windowPeer("mirror"),
};

/** An area of the shared screens, drawn in the launcher without a frame. */
export function LauncherArea({
  bridge,
  request,
  shown,
  onOpenSettings,
}: {
  bridge: Bridge;
  request: AreaRequest;
  /** Another view of the launcher is not in front of it. */
  shown: boolean;
  onOpenSettings: () => void;
}) {
  const { playback, onCard } = useWindowPlayback(bridge, "launcher");
  // What the screens themselves ask for, such as the card of a player in Chat.
  const [own, setOwn] = useState<AreaRequest>();
  useEffect(() => setOwn(undefined), [request]);
  const openPlayer = useCallback(
    (playerId: string) => {
      playback.showCard(playerId);
      setOwn({ key: "chat", at: Date.now() });
    },
    [playback],
  );
  // No card of a ringing timer while the person has the timers in front of them.
  const [openKey, setOpenKey] = useState(request.key);
  useTimersInSight(shown && openKey === "timers");
  // An admin adds a GitHub token on the admin panel's page "Feedback".
  const addGithubToken = useCallback(async () => {
    const result = await openAdminPanel(
      bridge,
      (url) => invoke("open_page", { url }),
      "feedback",
    );
    return result.ok ? undefined : result.error;
  }, [bridge]);
  return (
    <DesktopScreens
      frameless
      onAddGithubToken={addGithubToken}
      bridge={bridge}
      startArea={request.key}
      areaRequest={own ?? request}
      assistantWindow={assistantWindow}
      playback={playback}
      onCard={onCard}
      onOpenPlayer={openPlayer}
      onOpenSettings={onOpenSettings}
      onOpenKeyChange={setOpenKey}
      covered={!shown}
    />
  );
}
