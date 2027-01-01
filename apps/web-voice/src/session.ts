import {
  announcementOf,
  isAboutChosenDevice,
  rejectsDevice,
  voiceStepDoneLocation,
  voiceStepLocation,
} from "@heem/app-frame/setup-screens";
import type {
  Bridge,
  ConnectFailure,
  DeviceIdentity,
  DeviceWaitingRegistration,
  Envelope,
  Messages,
  RefusedReason,
  WaitingRegistration,
} from "@heem/bridge";
import type { BrowserPlatform } from "./browserPlatform";

/** The dots of a set-up that is taken up again while it waits for an admin. */
const WAITING_STEPS = 4;

/** How long home may take to answer that a request is taken back. */
export const WITHDRAW_WAIT_MS = 3000;

/**
 * When it is asked again whether the removal is stored: after the core has made
 * room for it, for which it takes some seconds itself.
 */
export const REMOVAL_WAIT_MS = 5000;

const after = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));

/** Why a household device waits no more: an admin said no, or its invite ended. */
export type RefusedWhy = "not_approved" | "invite";

/** Whose the browser is set up as. */
export type SetUpAs = "household" | "personal";

/** The request of a household device, which an admin approves. */
export type RequestToJoin = {
  waitingToken: string;
  /** The number of dots. */
  steps: number;
  /** Home knows the request on this connection, so it can take it back. */
  isAnnounced: boolean;
  /** Home did not answer when the person wanted to stop. */
  isWithdrawalLost: boolean;
};

/** What the page shows. */
export type View =
  /** Not known yet whether this browser is set up, or home has not said more. */
  | { at: "starting" }
  /** The same, and home cannot be reached. */
  | { at: "out_of_reach" }
  /** The first set-up of the server comes first. */
  | { at: "finish_set_up" }
  /** With `approved` an admin took this device in: only its name is left. */
  | { at: "set_up"; approved?: RequestToJoin }
  /** `matchNumber`: not known until home has said it. */
  | (RequestToJoin & { at: "waiting"; matchNumber?: number })
  | { at: "refused"; why: RefusedWhy }
  | { at: "not_saved"; isTrying: boolean }
  /** Signed in as a person: the last step of the set-up, recording their voice. */
  | { at: "voice_step" }
  | { at: "first"; setUpAs?: SetUpAs };

export type Session = {
  /** An admin has to approve: keep that, and then show it. */
  keepWaiting(registration: WaitingRegistration, steps: number): void;
  /**
   * The person waits no more, or was refused, and begins again. Who waits does so
   * only once home took the request back.
   */
  startOver(): void;
  /** Ask home again whether its first set-up is finished, with a new hello. */
  lookAgain(): void;
  /** "Try again" on the page that says that something was not saved. */
  saveAgain(): void;
  /**
   * The step for the voice is over: open the app. `isSettled`: it was offered, or
   * home has the voice. Otherwise it comes back at the next start.
   */
  finishVoiceStep(isSettled: boolean): void;
};

/**
 * Follow whether this browser is set up, and as what. The set-up is over only
 * when the core says that the browser stored the sign-in, and the waiting shows
 * only once it is stored.
 *
 * Nothing is heard after the bridge is closed. Call it as soon as the bridge is
 * open: it keeps what comes itself until it knows what this browser kept. The
 * bridge does not, once the frame listens too.
 */
export function followSignIn(
  bridge: Bridge,
  platform: BrowserPlatform,
  handlers: {
    show: (view: View) => void;
    /**
     * Home greeted this browser, or there is no connection. `failure` says what
     * kept one from being made: `older_server` when home is in reach, and older
     * than this page.
     */
    onConnection: (isReached: boolean, failure?: ConnectFailure) => void;
    /**
     * Comes after `onConnection` when home is older than this page, and this
     * browser is not set up and waits for no admin: it holds nothing to keep.
     */
    onOlderHomeForNobody: () => void;
    /** Home signed this browser in on the open connection. */
    onSignedIn: () => void;
    /** A reset or a sign-out is noted, and goes on until the page loads anew. */
    isResetUnderWay: () => boolean;
    /** This page and the server are of versions that do not work together. */
    onUpdateNeeded: () => void;
    /** What this browser stored cannot be read. */
    onUnreadable: () => void;
  },
): Session {
  let view: View = { at: "starting" };
  // What this device announces itself with, from when home says that it waits.
  let waiting: WaitingRegistration | undefined;
  let waitingSteps = WAITING_STEPS;
  let save: () => Promise<void> = async () => {};
  let isLeaving = false;
  let isConnected = false;
  // Home said on this connection that this device waits. Before that it may still
  // make a new request, which the old token does not take back.
  let isAnnounced = false;
  // What home said of the request last, also on an earlier connection.
  let isApproved = false;
  let matchNumber: number | undefined;
  let isWithdrawalLost = false;
  // Home said on this connection that its own first set-up is not finished.
  let isSetUpNeeded = false;
  // Runs out when home does not answer that it took the request back.
  let withdrawal: ReturnType<typeof setTimeout> | undefined;
  // Home removed this browser: nothing that it says counts until a new page.
  let isRemoved = false;

  const show = (next: View) => {
    view = next;
    if (!isLeaving) handlers.show(next);
  };

  /** This browser has a sign-in: only its removal goes back to the set-up. */
  const isSignedIn = () => view.at === "first" || view.at === "voice_step";

  const loadAnew = () => {
    if (isLeaving) return;
    isLeaving = true;
    platform.loadAnew();
  };

  /** Do what has to be stored. When it is not, the page offers to try again. */
  const store = (what: () => Promise<boolean>) => {
    save = async () => {
      const isStored = await what().catch(() => false);
      if (!isStored && !isSignedIn()) {
        show({ at: "not_saved", isTrying: false });
      }
    };
    void save();
  };

  const keepsRegistration = async (
    ask: () => Promise<Envelope>,
  ): Promise<boolean> =>
    (await ask()).type === "device_copy.waiting_registration";

  /** The waiting, or after it the pane with the name. */
  const showRequest = () => {
    if (!waiting) return;
    const request: RequestToJoin = {
      waitingToken: waiting.waiting_token,
      steps: waitingSteps,
      isAnnounced,
      isWithdrawalLost,
    };
    if (isApproved) show({ at: "set_up", approved: request });
    else show({ at: "waiting", matchNumber, ...request });
  };

  const isRequestShown = () =>
    view.at === "waiting" || (view.at === "set_up" && !!view.approved);

  /** Show what changed of the request, when it is the request that shows. */
  const showRequestAnew = () => {
    if (isRequestShown()) showRequest();
  };

  const keepWaiting = (registration: WaitingRegistration, steps: number) => {
    waiting = registration;
    waitingSteps = steps;
    store(async () => {
      const isKept = await keepsRegistration(() =>
        bridge.request("device_copy.waiting_registration_save", registration),
      );
      // Meanwhile an admin may have said yes or no.
      if (isKept && waiting === registration) showRequest();
      return isKept || waiting !== registration;
    });
  };

  /** Home answered the announcement, or an admin has approved it since. */
  const onRequest = (waiting_token: string) => {
    isAnnounced = true;
    // Home did not know the request any more and made a new one.
    if (waiting && waiting.waiting_token !== waiting_token) {
      keepWaiting({ waiting_token }, waitingSteps);
    } else showRequestAnew();
  };

  const forgetsWaiting = () =>
    keepsRegistration(() =>
      bridge.request("device_copy.waiting_registration_forget", {}),
    );

  /** Home did not say that it took the request back: the waiting goes on. */
  const withdrawalFailed = () => {
    clearTimeout(withdrawal);
    withdrawal = undefined;
    isWithdrawalLost = true;
    showRequestAnew();
  };

  /**
   * Home took the request back, also when it says so late. Only now the token may
   * go: without it nobody could take the request back any more.
   */
  const onWithdrawn = () => {
    clearTimeout(withdrawal);
    withdrawal = undefined;
    if (!waiting) return;
    waiting = undefined;
    store(async () => {
      const isForgotten = await forgetsWaiting();
      if (isForgotten) loadAnew();
      return isForgotten;
    });
  };

  /**
   * Home removed this browser. Nothing of the last person shows from now on, and
   * the page begins again once the browser stored the removal: a new page would
   * open the first screen before that. Forgetting is answered only then.
   */
  const leaveAfterRemoval = () => {
    isRemoved = true;
    const forgotten = platform.forgetPerson();
    show({ at: "starting" });
    const isStored = () => forgetsWaiting().catch(() => false);
    store(async () => {
      if (!(await isStored())) {
        await after(REMOVAL_WAIT_MS);
        if (!(await isStored())) return false;
      }
      await forgotten;
      loadAnew();
      return true;
    });
  };

  /** Announce the device that waits again: home knows nothing of it here. */
  const announce = async (registration: WaitingRegistration) => {
    const announcement = await announcementOf(
      platform,
      registration.waiting_token,
    );
    if (waiting === registration) {
      bridge.send("signin.ask_to_join", announcement);
    }
  };

  /**
   * A welcome does not say whether the first set-up is finished: when it is not,
   * `setup.needed` comes right after it. So the answer to any later question
   * tells that it is.
   */
  const lookWhetherToSetUp = async () => {
    await bridge.request("signin.methods_read", {});
    if (isSetUpNeeded) return;
    if (view.at === "starting" || view.at === "out_of_reach") {
      show({ at: "set_up" });
    }
    // Finished meanwhile. The server may now send the page on to the household's
    // address.
    if (view.at === "finish_set_up") loadAnew();
  };

  /** Whose device it is: known without home. */
  const readSetUpAs = async () => {
    const answer = await bridge.request("device_copy.identity_read", {});
    if (answer.type !== "device_copy.identity" || view.at !== "first") return;
    const { person_id, household } = answer.body as DeviceIdentity;
    if (household) show({ at: "first", setUpAs: "household" });
    else if (person_id) show({ at: "first", setUpAs: "personal" });
  };

  const openFirstScreen = () => {
    // The step stays until the person is done with it.
    if (view.at === "voice_step") return;
    waiting = undefined;
    if (view.at !== "first") show({ at: "first" });
    void readSetUpAs().catch(() => {});
  };

  /** The core keeps that the step is left, also when the page loads anew. */
  const openVoiceStep = () => {
    waiting = undefined;
    bridge.send("session.page_location", { location: voiceStepLocation });
    show({ at: "voice_step" });
  };

  const onWelcome = (welcome: Messages["session.welcome"]) => {
    handlers.onConnection(true);
    if (welcome.device) {
      handlers.onSignedIn();
      openFirstScreen();
    } else if (!rejectsDevice(welcome)) return;
    else if (isSignedIn()) {
      // The reset clears the browser and loads anew, or says that it cannot.
      if (!handlers.isResetUnderWay()) leaveAfterRemoval();
    } else if (waiting && view.at !== "finish_set_up") void announce(waiting);
    else if (
      view.at === "starting" ||
      view.at === "out_of_reach" ||
      view.at === "finish_set_up"
    ) {
      void lookWhetherToSetUp().catch(() => {});
    }
  };

  const onRefused = (reason: RefusedReason) => {
    // The pane with the name has the person choose again, or confirm.
    if (isAboutChosenDevice(reason)) return;
    if (reason === "setup_not_finished") show({ at: "finish_set_up" });
    // Any other refusal is told by the pane that asked.
    if (!waiting || reason === "setup_not_finished") return;
    waiting = undefined;
    const why = reason === "not_approved" ? "not_approved" : "invite";
    store(async () => {
      const isForgotten = await forgetsWaiting();
      if (isForgotten) show({ at: "refused", why });
      return isForgotten;
    });
  };

  const hear = ({ type, body }: Envelope) => {
    if (isLeaving || isRemoved) return;
    if (type === "session.welcome") {
      isConnected = true;
      isSetUpNeeded = false;
      // Also after a switch of connections, which tells of no loss.
      isAnnounced = false;
      showRequestAnew();
      onWelcome(body as Messages["session.welcome"]);
    } else if (type === "session.connect_failed") {
      isConnected = false;
      isAnnounced = false;
      const { failure } = body as Messages["session.connect_failed"];
      handlers.onConnection(false, failure);
      if (withdrawal) withdrawalFailed();
      showRequestAnew();
      if (view.at === "starting") show({ at: "out_of_reach" });
      // Not on `not_saved`: home may have signed this browser in already.
      const holdsNothing =
        !waiting &&
        (view.at === "out_of_reach" ||
          view.at === "finish_set_up" ||
          view.at === "set_up");
      if (failure === "older_server" && holdsNothing) {
        handlers.onOlderHomeForNobody();
      }
    } else if (type === "session.update_needed") handlers.onUpdateNeeded();
    else if (type === "setup.needed") {
      isSetUpNeeded = true;
      if (!isSignedIn()) show({ at: "finish_set_up" });
    } else if (type === "signin.withdrawn") onWithdrawn();
    else if (type === "signin.granted") {
      const { person } = body as Messages["signin.granted"];
      handlers.onSignedIn();
      // A device of the household has no person whose voice it could record.
      if (person && !isSignedIn()) openVoiceStep();
      else openFirstScreen();
    } else if (type === "signin.not_saved") {
      save = async () => {
        // It is answered with `signin.granted`, or with this again. Rejected: no
        // sign-in waits any more, so the page begins again.
        await bridge
          .request("session.keep_sign_in_again", {})
          .catch(() => loadAnew());
      };
      show({ at: "not_saved", isTrying: false });
    } else if (type === "signin.waiting") {
      const waits = body as Messages["signin.waiting"];
      isApproved = false;
      matchNumber = waits.match_number;
      onRequest(waits.waiting_token);
    } else if (type === "signin.approved") {
      isApproved = true;
      onRequest((body as Messages["signin.approved"]).waiting_token);
    } else if (type === "signin.refused") {
      onRefused((body as Messages["signin.refused"]).reason);
    }
  };

  // What came before it is known what this browser kept.
  let early: Envelope[] | undefined = [];
  bridge.subscribe((envelope) => {
    if (early) early.push(envelope);
    else hear(envelope);
  });

  /** What this browser kept, before anything that home says is heard. */
  const start = async () => {
    const [identity, registration] = await Promise.all([
      bridge.request("device_copy.identity_read", {}),
      bridge.request("device_copy.waiting_registration_read", {}),
    ]);
    if (
      identity.type !== "device_copy.identity" ||
      registration.type !== "device_copy.waiting_registration"
    ) {
      handlers.onUnreadable();
      return;
    }
    const kept = early ?? [];
    const { device_id, person_id } = identity.body as DeviceIdentity;
    // The core says where the page was before it answers anything. The step is
    // left after another person took over this browser, or a new page during it.
    const isStepLeft = kept.some(
      ({ type, body }) =>
        type === "session.page_location" &&
        (body as Messages["session.page_location"]).location ===
          voiceStepLocation,
    );
    if (device_id && person_id && isStepLeft) show({ at: "voice_step" });
    else if (device_id) openFirstScreen();
    else {
      waiting = (registration.body as DeviceWaitingRegistration).registration;
      showRequest();
    }
    early = undefined;
    for (const envelope of kept) hear(envelope);
  };
  // It rejects only when the bridge is closed.
  void start().catch(() => {});

  return {
    keepWaiting,
    startOver() {
      if (view.at === "refused") return loadAnew();
      // Only home can take the request back. Set: it was asked already.
      if (!isRequestShown() || !waiting || !isAnnounced || withdrawal) return;
      isWithdrawalLost = false;
      showRequest();
      const { waiting_token } = waiting;
      withdrawal = setTimeout(withdrawalFailed, WITHDRAW_WAIT_MS);
      bridge.send("signin.withdraw", { waiting_token });
    },
    lookAgain() {
      // One that is not answered yet is not cut off by the next.
      if (view.at !== "finish_set_up" || !isConnected) return;
      isConnected = false;
      bridge.send("session.connect", { address: window.location.host });
    },
    saveAgain() {
      show({ at: "not_saved", isTrying: true });
      void save();
    },
    finishVoiceStep(isSettled) {
      if (view.at !== "voice_step") return;
      if (isSettled) {
        bridge.send("session.page_location", {
          location: voiceStepDoneLocation,
        });
      }
      show({ at: "first", setUpAs: "personal" });
    },
  };
}
