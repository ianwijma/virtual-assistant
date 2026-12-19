import type { VendorToolName, VendorToolState } from "@heem/bridge";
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
import { useEffect, useState } from "react";
import { TOOL_TITLES, type VendorToolsApi } from "./api";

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
  onState: (state: VendorToolState) => void;
}) {
  const { state, api, onState } = props;
  const toolName = state.tool_name;
  const [problem, setProblem] = useState("");
  const [working, setWorking] = useState(false);
  const [pastedCode, setPastedCode] = useState("");

  const run = (action: () => Promise<VendorToolState>) => {
    setWorking(true);
    setProblem("");
    action().then(
      (changed) => {
        onState(changed);
        setWorking(false);
      },
      (error: unknown) => {
        setProblem(messageOf(error));
        setWorking(false);
      },
    );
  };

  const { install, sign_in: signIn } = state;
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
                    onValueChange={setPastedCode}
                  />
                  <Button
                    kind="primary"
                    waiting={working}
                    disabled={pastedCode.trim() === ""}
                    onClick={() => {
                      const code = pastedCode.trim();
                      setPastedCode("");
                      run(() =>
                        api.sendCode(toolName, signIn.sign_in_attempt_id, code),
                      );
                    }}
                  >
                    Send
                  </Button>
                </div>
              ) : null}
              <Button
                className="self-start"
                disabled={working}
                onClick={() => {
                  setPastedCode("");
                  run(() =>
                    api.cancelSignIn(toolName, signIn.sign_in_attempt_id),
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

  const replace = (changed: VendorToolState) =>
    setTools((now) =>
      now.map((one) => (one.tool_name === changed.tool_name ? changed : one)),
    );

  useEffect(() => {
    let current = true;
    // A state pushed while the list is on its way is kept by the list's own answer.
    const stop = api.onStateChanged((changed) => {
      if (current) replace(changed);
    });
    api.list().then(
      (listed) => {
        if (current) setTools(listed);
      },
      (error: unknown) => {
        if (current) setLoadProblem(messageOf(error));
      },
    );
    return () => {
      current = false;
      stop();
    };
  }, [api]);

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
          onState={replace}
        />
      ))}
    </div>
  );
}
