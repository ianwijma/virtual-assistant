import type { ListedDevice, ListedInvite, WaitingDevice } from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DevicesApi } from "./api";
import { problemLine } from "./SheetOverlay";

/** What the Devices destination holds: the lists, the chosen device and the last problem. */
export type DevicesState = {
  devices: ListedDevice[];
  waiting: WaitingDevice[];
  invites: ListedInvite[];
  /** The id of the chosen device, waiting or not. */
  chosen?: string;
  setChosen: (device: string | undefined) => void;
  /** Loads the three lists again. */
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
): DevicesState {
  const [devices, setDevices] = useState<ListedDevice[]>([]);
  const [waiting, setWaiting] = useState<WaitingDevice[]>([]);
  const [invites, setInvites] = useState<ListedInvite[]>([]);
  const [chosen, setChosen] = useState<string>();
  const [problem, setProblem] = useState("");
  // Which load is the newest; an older answer is dropped.
  const loadId = useRef(0);

  const reload = useCallback(() => {
    loadId.current += 1;
    const mine = loadId.current;
    Promise.all([api.listDevices(), api.listWaiting(), api.listInvites()]).then(
      ([listed, waitingListed, invitesListed]) => {
        if (mine !== loadId.current) return;
        setDevices(listed);
        setWaiting(waitingListed);
        setInvites(invitesListed);
        setProblem("");
      },
      (error: unknown) => {
        if (mine !== loadId.current) return;
        setProblem(problemLine(error));
      },
    );
  }, [api]);

  // Not enabled (a member): nothing is asked.
  useEffect(() => {
    if (enabled) reload();
  }, [enabled, reload]);

  // While the Devices destination is open, a device that asks to join shows up.
  useEffect(() => {
    if (!enabled || !watching) return;
    const timer = setInterval(reload, WATCH_MILLISECONDS);
    return () => clearInterval(timer);
  }, [enabled, watching, reload]);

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
    chosen,
    setChosen,
    reload,
    withdraw,
    problem,
  };
}
