import type { Bridge, WaitingForApproval } from "@heem/bridge";
import { useCallback, useEffect, useRef, useState } from "react";
import type { AppPlatform } from "../platform/platform";
import { announcementOf, isAboutChosenDevice } from "./pairing";

/** How often an installed app tries to reach home again while it waits. */
export const TRY_HOME_AGAIN_MS = 5000;

/** How long home may take to answer that a request is taken back. */
const WITHDRAW_WAIT_MS = 3000;

type Request = {
  waitingToken: string;
  matchNumber?: number;
  isApproved: boolean;
  /** Home knows the request on this connection, so it can take it back. */
  isAnnounced: boolean;
  isAway: boolean;
  /** Home did not answer when the person wanted to stop. */
  isWithdrawalLost: boolean;
};

/** Why the request ended: the person took it back, or home refused it. */
export type RequestEnd = "withdrawn" | "not_approved" | "invite";

/**
 * The request of a household device that an admin approves, for an app whose
 * page does not follow it itself. It is announced again on each connection. The
 * core connects again by itself only to a server that signed the device in, so
 * this asks for it.
 */
export function useJoinRequest({
  bridge,
  device,
  connectAgain,
  onEnd,
}: {
  bridge: Bridge;
  device: Pick<AppPlatform, "capabilities" | "registrationForm">;
  connectAgain: () => void;
  onEnd: (why: RequestEnd) => void;
}) {
  const [request, setRequest] = useState<Request>();
  const now = useRef({ request, device, connectAgain, onEnd });
  now.current = { request, device, connectAgain, onEnd };
  const isOpen = request !== undefined;

  // Whether the connection on which home said that the device waits is gone.
  // Followed from before the device asks: it can go before the request is here.
  const isLost = useRef(false);
  useEffect(() => {
    const stops = [
      bridge.on("signin.waiting", () => {
        isLost.current = false;
      }),
      bridge.on("session.connect_failed", () => {
        isLost.current = true;
      }),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, [bridge]);

  useEffect(() => {
    if (!isOpen) return;
    const change = (changed: Partial<Request>) =>
      setRequest((before) => before && { ...before, ...changed });
    const end = (why: RequestEnd) => {
      setRequest(undefined);
      now.current.onEnd(why);
    };
    let next: ReturnType<typeof setTimeout> | undefined;
    let isStopped = false;
    const announce = async () => {
      const token = now.current.request?.waitingToken;
      const announcement = await announcementOf(now.current.device, token);
      if (!isStopped) bridge.send("signin.ask_to_join", announcement);
    };
    const waitForHome = () => {
      change({ isAnnounced: false, isAway: true });
      clearTimeout(next);
      next = setTimeout(() => now.current.connectAgain(), TRY_HOME_AGAIN_MS);
    };
    if (isLost.current) waitForHome();
    const stops = [
      bridge.on("signin.waiting", ({ waiting_token, match_number }) =>
        change({
          waitingToken: waiting_token,
          matchNumber: match_number,
          isApproved: false,
          isAnnounced: true,
        }),
      ),
      bridge.on("signin.approved", ({ waiting_token }) =>
        change({
          waitingToken: waiting_token,
          isApproved: true,
          isAnnounced: true,
        }),
      ),
      bridge.on("session.connect_failed", waitForHome),
      bridge.on("session.welcome", () => {
        clearTimeout(next);
        change({ isAway: false });
        void announce();
      }),
      bridge.on("signin.refused", ({ reason }) => {
        // The pane with the name tells that one.
        if (isAboutChosenDevice(reason)) return;
        end(reason === "not_approved" ? "not_approved" : "invite");
      }),
      bridge.on("signin.withdrawn", () => end("withdrawn")),
    ];
    return () => {
      isStopped = true;
      clearTimeout(next);
      for (const stop of stops) stop();
    };
  }, [bridge, isOpen]);

  // Runs out when home does not say that it took the request back.
  const late = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    if (!isOpen) return;
    return () => {
      clearTimeout(late.current);
      late.current = undefined;
    };
  }, [isOpen]);

  const begin = useCallback((asked: WaitingForApproval) => {
    setRequest({
      waitingToken: asked.waiting_token,
      matchNumber: asked.match_number,
      isApproved: false,
      isAnnounced: true,
      isAway: false,
      isWithdrawalLost: false,
    });
  }, []);

  const startOver = () => {
    if (!request?.isAnnounced || late.current) return;
    setRequest({ ...request, isWithdrawalLost: false });
    late.current = setTimeout(() => {
      late.current = undefined;
      setRequest((before) => before && { ...before, isWithdrawalLost: true });
    }, WITHDRAW_WAIT_MS);
    bridge.send("signin.withdraw", { waiting_token: request.waitingToken });
  };

  return {
    request,
    begin,
    /** The device is signed in: nothing is followed any more. */
    close: () => setRequest(undefined),
    /** Only home can take the request back. */
    startOver: request?.isAnnounced ? startOver : undefined,
    problem:
      request?.isWithdrawalLost && !request.isAway
        ? "Home did not answer. Try again."
        : undefined,
  };
}
