import type {
  ListedDevice,
  ListedInvite,
  OpenWithoutSignIn,
  WaitingDevice,
} from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import {
  type Dispatch,
  type SetStateAction,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import type { DevicesApi } from "./api";
import { problemLine } from "./SheetOverlay";

/** What the Devices destination holds: the lists, the chosen device and the last problem. */
export type DevicesState = {
  devices: ListedDevice[];
  waiting: WaitingDevice[];
  invites: ListedInvite[];
  /** What is open without a sign-in. */
  notSignedIn: OpenWithoutSignIn[];
  /** The id of the chosen device, waiting or not. */
  chosen?: string;
  setChosen: Dispatch<SetStateAction<string | undefined>>;
  /** Loads the lists again. */
  reload: () => void;
  /** Withdraws an invite, then reloads. */
  withdraw: (code: string) => void;
  /** One line about the last failed call; empty when there is none. */
  problem: string;
};

const WATCH_MILLISECONDS = 5000;

/** Holds the Devices lists, so the frame needs only a few lines. */
export function useDevices(
  api: DevicesApi,
  enabled = true,
  /** True while the Devices destination is open: the lists reload every 5 seconds. */
  watching = false,
  /** A member: only the devices list is read; the other lists are admin-only. */
  member = false,
  /** The device whose page is open at the start: the one with unsaved changes. */
  openAtStart?: string,
): DevicesState {
  const [devices, setDevices] = useState<ListedDevice[]>([]);
  const [waiting, setWaiting] = useState<WaitingDevice[]>([]);
  const [invites, setInvites] = useState<ListedInvite[]>([]);
  const [notSignedIn, setNotSignedIn] = useState<OpenWithoutSignIn[]>([]);
  const [chosen, setChosen] = useState(openAtStart);
  const [problem, setProblem] = useState("");
  // Which load is the newest; an older answer is dropped.
  const loadId = useRef(0);

  /** Loads the lists; the promise settles when this load is done. */
  const load = useCallback((): Promise<void> => {
    loadId.current += 1;
    const mine = loadId.current;
    return Promise.all([
      api.listDevices(),
      member ? Promise.resolve([]) : api.listWaiting(),
      member ? Promise.resolve([]) : api.listInvites(),
      member ? Promise.resolve([]) : api.listNotSignedIn(),
    ]).then(
      ([listed, waitingListed, invitesListed, open]) => {
        if (mine !== loadId.current) return;
        setDevices(listed);
        setWaiting(waitingListed);
        setInvites(invitesListed);
        setNotSignedIn(open);
        setProblem("");
      },
      (error: unknown) => {
        if (mine !== loadId.current) return;
        setProblem(problemLine(error));
      },
    );
  }, [api, member]);
  const reload = useCallback(() => {
    void load();
  }, [load]);

  // Not enabled (a member): nothing is asked.
  useEffect(() => {
    if (enabled) reload();
  }, [enabled, reload]);

  // While the Devices destination is open, a device that asks to join shows up.
  useEffect(() => {
    if (!enabled || !watching) return;
    // The next poll waits until the current load has settled.
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = () => {
      timer = setTimeout(() => {
        askInBackground(load).then(() => {
          if (!stopped) poll();
        });
      }, WATCH_MILLISECONDS);
    };
    poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [enabled, watching, load]);

  const withdraw = useCallback(
    (code: string) => {
      api.withdrawInvite(code).then(reload, (error: unknown) => {
        setProblem(problemLine(error));
      });
    },
    [api, reload],
  );

  return {
    devices,
    waiting,
    invites,
    notSignedIn,
    chosen,
    setChosen,
    reload,
    withdraw,
    problem,
  };
}
