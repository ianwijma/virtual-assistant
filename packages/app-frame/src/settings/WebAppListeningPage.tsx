import type { Bridge } from "@heem/bridge";
import { Banner, Button, Setting, SettingsGroup, Toggle } from "@heem/ui";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { readOwnDeviceSettings } from "../screens/ownDeviceSettings";
import {
  readDeviceSetting,
  tryToSaveDeviceSetting,
} from "../screens/usePinnedAreas";

/** Whether a web app hears the wake word. Its functions stay the same. */
export interface WebAppListeningApi {
  subscribe: (listener: () => void) => () => void;
  /** While the page is open and in view. Undefined until it is read. */
  isOn: () => boolean | undefined;
  /**
   * Call it in the touch itself: the browser may ask for the microphone. It holds
   * at once, and is saved until the browser has kept it.
   */
  choose: (isOn: boolean) => void;
  /** What was chosen last is not kept yet. The page of the switch says so. */
  isNotKept: () => boolean;
}

/** What the page Listening of a web app needs. */
export type WebAppListeningSetup = {
  api: WebAppListeningApi;
  bridge: Bridge;
  /** Why the wake word is not heard now, with what the person can do. */
  notice?: ReactNode;
};

const subscribeNothing = () => () => {};
const notKnown = () => undefined;

export function useHearsInView(api: WebAppListeningApi | undefined) {
  return useSyncExternalStore(
    api?.subscribe ?? subscribeNothing,
    api?.isOn ?? notKnown,
  );
}

const kept = () => false;

export function useIsNotKept(api: WebAppListeningApi | undefined) {
  return useSyncExternalStore(
    api?.subscribe ?? subscribeNothing,
    api?.isNotKept ?? kept,
  );
}

const MODE_KEY = "conversation_mode";

/** Whether the assistant listens on after an answer: a setting of this device. */
function useListensOn(bridge: Bridge) {
  const [isOn, setIsOn] = useState(false);
  const [isRefused, setIsRefused] = useState(false);
  // Saves go one after the other, each on the version the one before made.
  const queue = useRef<Promise<void>>(Promise.resolve());
  const read = useCallback(async () => {
    const own = await readOwnDeviceSettings(bridge);
    setIsOn(readDeviceSetting(own, MODE_KEY).value === "continuous");
  }, [bridge]);
  useEffect(() => {
    const follow = () =>
      void read().catch((error) =>
        console.warn("settings: listening on could not be read", error),
      );
    follow();
    return bridge.on("device_copy.settings_changed", follow);
  }, [bridge, read]);
  const save = async (next: boolean) => {
    const own = await readOwnDeviceSettings(bridge);
    const { saved } = readDeviceSetting(own, MODE_KEY);
    const outcome = await tryToSaveDeviceSetting(
      bridge,
      saved,
      MODE_KEY,
      next ? "continuous" : "assistant_decides",
    );
    // One that waits is sent when home is back.
    if (outcome !== "applied" && outcome !== "waiting") {
      throw new Error("the setting was not taken");
    }
  };
  const change = (next: boolean) => {
    setIsOn(next);
    setIsRefused(false);
    queue.current = queue.current
      .then(() => save(next))
      .catch(async () => {
        setIsRefused(true);
        await read();
      })
      .catch(() => {});
  };
  return { isOn, isRefused, change };
}

/**
 * On a switch for the wake word: any other touch on the page may start the
 * microphone, but one on this switch may be the one that turns it off.
 */
export const listeningSwitch = { "data-listening-switch": "" };

export const IN_VIEW = "While Heem is open and in view";
const LISTENS_ON = "Listen on without the wake word";

/**
 * The page Listening of the Voice group, in a web app (decision 2726). Both
 * switches act at once, not through the draft: a microphone that is switched off
 * closes now.
 */
export function WebAppListeningPage({
  setup: { api, bridge, notice },
  voiceRecorded,
  onRecordVoice,
}: {
  setup: WebAppListeningSetup;
  /** Undefined while not known. Listening on needs the voice. */
  voiceRecorded?: boolean;
  onRecordVoice?: () => void;
}) {
  const hearsInView = useHearsInView(api);
  const listensOn = useListensOn(bridge);
  const isNotKept = useIsNotKept(api);
  return (
    <div className="flex flex-col gap-4 py-3">
      {isNotKept || listensOn.isRefused ? (
        <Banner kind="error">Your changes were not saved. Try again.</Banner>
      ) : null}
      {notice}
      {/* A switch that could not be read is not shown as off. */}
      {hearsInView === undefined ? null : (
        <SettingsGroup heading="Hears the wake word">
          <Setting
            title={IN_VIEW}
            description="Whoever says it counts as you. The browser shows that the microphone is on."
          >
            <Toggle
              aria-label={IN_VIEW}
              {...listeningSwitch}
              checked={hearsInView}
              onCheckedChange={api.choose}
            />
          </Setting>
        </SettingsGroup>
      )}
      <SettingsGroup heading="After an answer">
        <Setting
          title={LISTENS_ON}
          description="Until it is quiet for a while. Needs your recorded voice."
        >
          <Toggle
            aria-label={LISTENS_ON}
            disabled={!voiceRecorded}
            checked={listensOn.isOn && voiceRecorded === true}
            onCheckedChange={listensOn.change}
          />
        </Setting>
      </SettingsGroup>
      {voiceRecorded === false ? (
        <Banner
          kind="warning"
          action={
            onRecordVoice ? (
              <Button size="small" onClick={onRecordVoice}>
                Record your voice
              </Button>
            ) : null
          }
        >
          Record your voice first. Heem then stops listening when it is not you
          who speaks.
        </Banner>
      ) : null}
    </div>
  );
}
