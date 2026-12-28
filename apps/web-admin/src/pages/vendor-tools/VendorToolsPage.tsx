import type { VendorToolName, VendorToolState } from "@heem/bridge";
import { askInBackground } from "@heem/screens/waits";
import {
  Banner,
  Bar,
  Button,
  Chip,
  Field,
  Link,
  PageHead,
  SettingsGroup,
  SettingsLine,
} from "@heem/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useUnsavedForm } from "../../frame/unsavedForm";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import { TOOL_TITLES, type VendorToolsApi } from "./api";

/** Before a tool's name: that a code was pasted for it, kept for the tab. */
export const VENDOR_CODE_FORMS = "panel/ai-tools/";

/** How often the list is asked again while a stage is under way. */
export const RELIST_MS = 3000;

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** The chip of the sign-in, by its stage. */
function signInChip(state: VendorToolState) {
  switch (state.sign_in.type) {
    case "signed_in":
      return (
        <Chip kind="success" dot>
          Signed in
        </Chip>
      );
    case "waiting":
      return (
        <Chip kind="label" dot>
          Waiting for the sign-in
        </Chip>
      );
    case "signed_out":
      return (
        <Chip kind="label" dot>
          Not signed in
        </Chip>
      );
    default:
      return null;
  }
}

/** One card: the install and the sign-in of one tool. */
function ToolCard(props: {
  state: VendorToolState;
  api: VendorToolsApi;
  /** Goes up when the connection is lost or back: a request from before gets no answer. */
  connection: number;
  onState: (state: VendorToolState) => void;
  /** The server refused: the page asks the list again. */
  onRefused: () => void;
  onCancelled: (signInAttemptId: string) => void;
}) {
  const { state, api, connection, onState, onRefused, onCancelled } = props;
  const toolName = state.tool_name;
  const [problem, setProblem] = useState("");
  // The connection a request is on its way on; a newer one drops it.
  const [workingOn, setWorkingOn] = useState<number | null>(null);
  const working = workingOn === connection;
  const latestConnection = useRef(connection);
  latestConnection.current = connection;
  const { install, sign_in: signIn } = state;
  // The pasted code belongs to one waiting attempt.
  const attemptId =
    signIn.type === "waiting" ? signIn.sign_in_attempt_id : null;
  const [pasted, setPasted] = useState({ attemptId, code: "" });
  const pastedCode = pasted.attemptId === attemptId ? pasted.code : "";
  // The code signs in, so it is never kept in the browser: only the attempt
  // one was pasted for is, to ask for it again after the page was loaded again.
  const formName = VENDOR_CODE_FORMS + toolName;
  const [lostFor, setLostFor] = useState(() => keptTyped<string>(formName));
  const codeLost = attemptId !== null && lostFor === attemptId;
  useKeptWhileOpen(
    formName,
    pastedCode !== "" || codeLost ? attemptId : undefined,
  );
  const setPastedCode = (code: string) => {
    setLostFor(undefined);
    setPasted({ attemptId, code });
  };

  const run = (action: () => Promise<VendorToolState>, before?: () => void) => {
    const startedOn = connection;
    setWorkingOn(startedOn);
    setProblem("");
    // Whether the server took it.
    return action().then(
      (changed) => {
        if (latestConnection.current !== startedOn) return false;
        before?.();
        onState(changed);
        setWorkingOn(null);
        return true;
      },
      (error: unknown) => {
        if (latestConnection.current !== startedOn) return false;
        setProblem(messageOf(error));
        setWorkingOn(null);
        onRefused();
        return false;
      },
    );
  };

  const sendCode = async () => {
    const code = pastedCode.trim();
    if (attemptId === null || code === "") return false;
    setPastedCode("");
    return run(() => api.sendCode(toolName, attemptId, code));
  };
  useUnsavedForm(
    pastedCode.trim() === ""
      ? undefined
      : {
          name: "The pasted code",
          saveLabel: "Send",
          isSaving: false,
          save: sendCode,
        },
  );

  const installed = state.installed_version !== null;
  const downloading = install.type === "downloading";
  const outdated = installed && state.installed_version !== state.fixed_version;

  return (
    <SettingsGroup heading={TOOL_TITLES[toolName]}>
      {problem ? (
        <Banner kind="error" className="rounded-t-[inherit]">
          {problem}
        </Banner>
      ) : null}
      <SettingsLine>
        <div className="flex items-center gap-3">
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="type-body">
              {installed
                ? `Installed: version ${state.installed_version}`
                : "Not installed"}
            </span>
            <span className="type-label text-text-2">
              Fixed version: {state.fixed_version}
            </span>
          </span>
          {!installed && !downloading ? (
            <Button
              kind="primary"
              waiting={working}
              onClick={() => run(() => api.install(toolName))}
            >
              Install
            </Button>
          ) : null}
          {outdated && !downloading ? (
            <Button
              kind="primary"
              waiting={working}
              onClick={() => run(() => api.update(toolName))}
            >
              Update
            </Button>
          ) : null}
        </div>
        {install.type === "downloading" ? (
          <>
            <span className="type-label text-text-2">
              Downloading and checking: {install.percent}%
            </span>
            <Bar value={install.percent} label="Download" />
          </>
        ) : null}
        {install.type === "failed" ? (
          <Banner kind="error">{install.reason}</Banner>
        ) : null}
      </SettingsLine>
      {installed ? (
        <SettingsLine>
          <div className="flex items-center gap-3">
            <span className="type-body min-w-0 flex-1">Sign-in</span>
            {signInChip(state)}
          </div>
          {state.sign_in_warning ? (
            <Banner
              kind="warning"
              action={
                state.sign_in_warning.documentation_link ? (
                  <Link
                    href={state.sign_in_warning.documentation_link}
                    target="_blank"
                    rel="noreferrer"
                  >
                    The vendor's page
                  </Link>
                ) : undefined
              }
            >
              {state.sign_in_warning.warning_text}
            </Banner>
          ) : null}
          {signIn.type === "failed" ? (
            <Banner kind="error">{signIn.reason}</Banner>
          ) : null}
          {signIn.type === "waiting" ? (
            <>
              {signIn.link ? (
                <span className="type-label text-text-2">
                  Open{" "}
                  <Link href={signIn.link} target="_blank" rel="noreferrer">
                    {signIn.link}
                  </Link>
                </span>
              ) : (
                <span className="type-label text-text-2">
                  Waiting for the tool to give a link.
                </span>
              )}
              {signIn.user_code ? (
                <span className="type-label text-text-2">
                  Type this code on that page:{" "}
                  <span className="type-body-strong text-text">
                    {signIn.user_code}
                  </span>
                </span>
              ) : null}
              {signIn.needs_pasted_code ? (
                <div className="flex items-end gap-2">
                  <Field
                    label="Code from the page"
                    autoComplete="off"
                    value={pastedCode}
                    message={codeLost ? "Paste the code again." : undefined}
                    onValueChange={setPastedCode}
                  />
                  <Button
                    kind="primary"
                    waiting={working}
                    disabled={pastedCode.trim() === ""}
                    onClick={sendCode}
                  >
                    Send
                  </Button>
                </div>
              ) : null}
              <Button
                className="self-start"
                disabled={working}
                onClick={() => {
                  const cancelling = signIn.sign_in_attempt_id;
                  setPastedCode("");
                  run(
                    () => api.cancelSignIn(toolName, cancelling),
                    () => onCancelled(cancelling),
                  );
                }}
              >
                Cancel
              </Button>
            </>
          ) : signIn.type !== "signed_in" && !downloading ? (
            <Button
              kind="primary"
              className="self-start"
              waiting={working}
              onClick={() => run(() => api.signIn(toolName))}
            >
              Sign in
            </Button>
          ) : null}
        </SettingsLine>
      ) : null}
    </SettingsGroup>
  );
}

/** The AI tools page: one card per vendor tool, Claude Code and Codex. */
export function VendorToolsPage(props: { api: VendorToolsApi }) {
  const { api } = props;
  const [tools, setTools] = useState<VendorToolState[]>([]);
  const [loadProblem, setLoadProblem] = useState("");
  const [connection, setConnection] = useState(0);
  const alive = useRef(true);
  // A list request on its way; one at a time. A lost connection drops it.
  const listing = useRef(false);
  // Sign-in attempts this page cancelled: a late state of one is ignored.
  const cancelled = useRef(new Set<string>());

  const isCancelled = useCallback(
    (state: VendorToolState) =>
      state.sign_in.type === "waiting" &&
      cancelled.current.has(state.sign_in.sign_in_attempt_id),
    [],
  );

  const replace = useCallback(
    (changed: VendorToolState) => {
      if (!alive.current || isCancelled(changed)) return;
      setTools((now) =>
        now.map((one) => (one.tool_name === changed.tool_name ? changed : one)),
      );
    },
    [isCancelled],
  );

  // The list always gives the server's true state of both tools.
  const relist = useCallback(() => {
    if (listing.current) return;
    listing.current = true;
    api.list().then(
      (listed) => {
        listing.current = false;
        if (!alive.current) return;
        setLoadProblem("");
        setTools((now) =>
          listed.map((one) =>
            isCancelled(one)
              ? (now.find((kept) => kept.tool_name === one.tool_name) ?? one)
              : one,
          ),
        );
      },
      (error: unknown) => {
        listing.current = false;
        if (alive.current) setLoadProblem(messageOf(error));
      },
    );
  }, [api, isCancelled]);

  useEffect(() => {
    alive.current = true;
    // A state pushed while the list is on its way is kept by the list's own answer.
    const stopState = api.onStateChanged(replace);
    const stopConnection = api.onConnection((event) => {
      listing.current = false;
      setConnection((now) => now + 1);
      if (event === "back") relist();
    });
    relist();
    return () => {
      alive.current = false;
      stopState();
      stopConnection();
    };
  }, [api, replace, relist]);

  // While a stage is under way, ask again: the end of it may have gone to
  // another connection, or the attempt may have run out.
  const underWay = tools.some(
    (one) =>
      one.install.type === "downloading" || one.sign_in.type === "waiting",
  );
  useEffect(() => {
    if (!underWay) return;
    const timer = setInterval(() => askInBackground(relist), RELIST_MS);
    return () => clearInterval(timer);
  }, [underWay, relist]);

  const onCancelled = useCallback(
    (signInAttemptId: string) => {
      cancelled.current.add(signInAttemptId);
      relist();
    },
    [relist],
  );

  const order: VendorToolName[] = ["claude_code", "codex"];
  const sorted = [...tools].sort(
    (a, b) => order.indexOf(a.tool_name) - order.indexOf(b.tool_name),
  );

  return (
    <div className="flex flex-col gap-4">
      <PageHead
        title="AI tools"
        sentence="The vendors' tools that run a Claude or ChatGPT subscription on the server."
      />
      {loadProblem ? <Banner kind="error">{loadProblem}</Banner> : null}
      {sorted.map((state) => (
        <ToolCard
          key={state.tool_name}
          state={state}
          api={api}
          connection={connection}
          onState={replace}
          onRefused={relist}
          onCancelled={onCancelled}
        />
      ))}
    </div>
  );
}
