import {
  Banner,
  Button,
  Field,
  Link,
  List,
  Row,
  SettingsGroup,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { keepTyped, keptTyped } from "../../typed/keptTyped";
import { useTypedSecret } from "../../typed/useTyped";
import type { FeaturesInterface, GithubToken } from "./features";

/** Only that a token was typed is kept for the tab, never the token. */
const TOKEN_FORM = "features/feedback-token";

/** GitHub's page for a new token, with the name and the one right filled in. */
const NEW_TOKEN_LINK =
  "https://github.com/settings/tokens/new?description=Heem%20feedback&scopes=public_repo";
const SIGN_UP_LINK = "https://github.com/signup";

/** GitHub's page for a token that reaches only the repositories of `owner`. */
function ownRepositoryTokenLink(owner: string) {
  const fields = new URLSearchParams({
    name: "Heem feedback",
    target_name: owner,
    issues: "write",
  });
  return `https://github.com/settings/personal-access-tokens/new?${fields}`;
}

/** What the page says about the token, and whether a report can go out with it. */
export function tokenWords(token: GithubToken): {
  title: string;
  description: string;
} {
  const account = token.login ? `@${token.login}` : "your account";
  switch (token.check) {
    case "not_set":
      return {
        title: "No token yet",
        description: "With a token you send reports from here.",
      };
    case "works":
      return {
        title: "Your token works",
        description: `Reports are filed as ${account}.`,
      };
    case "rights_unknown":
      return {
        title: "Your token is stored",
        description: `It belongs to ${account}. GitHub does not say whether it may create issues.`,
      };
    case "lacks_right":
      return {
        title: "Your token cannot create issues",
        description: "It misses the right public_repo. Make a new one.",
      };
    case "not_accepted":
      return {
        title: "Your token does not work any more",
        description: "It may have expired. Make a new one.",
      };
    case "not_checked":
      return {
        title: "Your token is stored",
        description: "It could not be checked: GitHub did not answer.",
      };
  }
}

/** A report can be tried with this token. */
export function canSendWith(token: GithubToken | undefined): boolean {
  return (
    token?.check === "works" ||
    token?.check === "rights_unknown" ||
    token?.check === "not_checked"
  );
}

function OutsideLink(props: { href: string; children: ReactNode }) {
  return (
    <Link
      className="whitespace-normal!"
      href={props.href}
      target="_blank"
      rel="noopener noreferrer"
    >
      {props.children}
    </Link>
  );
}

/** How to make a token, for someone who has never made one. */
export function TokenSteps({ repository }: { repository: string }) {
  const owner = repository.split("/")[0] ?? "";
  return (
    <section
      aria-label="How to make a token"
      className="type-label flex flex-col gap-2 rounded-md bg-control p-3 text-text-2"
    >
      <p className="m-[0]">
        A token is a key. With it, Heem creates issues on GitHub in your name.
      </p>
      <p className="m-[0] [overflow-wrap:anywhere]">
        <b className="text-text">Is {repository} yours?</b> Then{" "}
        <OutsideLink href={ownRepositoryTokenLink(owner)}>
          make a token for only that one
        </OutsideLink>
        . Pick it under "Only select repositories", and go to step 3.
      </p>
      <p className="m-[0]">
        <b className="text-text">Is it someone else's?</b> Follow all steps.
      </p>
      <ol className="m-[0] flex list-decimal flex-col gap-2 pl-4">
        <li>
          Sign in to GitHub. No account?{" "}
          <OutsideLink href={SIGN_UP_LINK}>Create one</OutsideLink>, it is free.
        </li>
        <li>
          Open <OutsideLink href={NEW_TOKEN_LINK}>New token</OutsideLink>. Only{" "}
          <b className="text-text">public_repo</b> has to be ticked.
        </li>
        <li>
          Choose when it expires. Press{" "}
          <b className="text-text">Generate token</b> at the bottom.
        </li>
        <li>Copy the token and paste it below. GitHub shows it only once.</li>
      </ol>
      <p className="m-[0]">
        Know this: with public_repo, a token can also change the code in all
        your public repositories. GitHub has no smaller right for a repository
        of someone else.
      </p>
    </section>
  );
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** A sheet over the whole panel: the dimmed layer fills the window. */
function Layer(props: { onDismiss: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={props.onDismiss}>{props.children}</SheetLayer>
    </div>
  );
}

/** The steps and the field for a new token. The field is emptied at every send. */
function TokenSheet(props: {
  repository: string;
  replaces: boolean;
  onSave: (token: string) => Promise<void>;
  onClose: () => void;
}) {
  const { secret, setSecret, typeAgain } = useTypedSecret(TOKEN_FORM);
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState("");
  // Not run when the browser throws the page away.
  useEffect(() => () => keepTyped(TOKEN_FORM, undefined), []);
  const save = async () => {
    if (waiting || secret.trim() === "") return;
    setWaiting(true);
    setProblem("");
    setSecret("");
    try {
      await props.onSave(secret.trim());
    } catch (error) {
      setProblem(messageOf(error));
      setWaiting(false);
    }
  };
  return (
    <Layer onDismiss={props.onClose}>
      <Sheet
        kind="form"
        title={props.replaces ? "Replace your token" : "Add your GitHub token"}
        onClose={props.onClose}
        unsaved={secret.trim() === "" ? [] : ["Token"]}
        save={waiting ? "running" : problem ? "failed" : undefined}
        actions={
          <>
            <Button onClick={props.onClose}>Cancel</Button>
            <Button
              kind="primary"
              waiting={waiting}
              // The field is empty already while the token is sent.
              disabled={!waiting && secret.trim() === ""}
              onClick={() => void save()}
            >
              Save token
            </Button>
          </>
        }
      >
        {problem ? <Banner kind="error">{problem}</Banner> : null}
        <TokenSteps repository={props.repository} />
        <Field
          label="Token"
          type="password"
          autoComplete="off"
          hint="It stays on your server. Nobody sees it again, and only you can use it."
          message={typeAgain ? "Paste the token again." : undefined}
          disabled={waiting}
          value={secret}
          onValueChange={setSecret}
          onKeyDown={(event) => {
            if (event.key === "Enter") void save();
          }}
        />
      </Sheet>
    </Layer>
  );
}

/** Asks first, and stays open with what went wrong when it fails. */
export function AskSheet(props: {
  title: string;
  /** The words on the button that does it. */
  confirm: string;
  danger?: boolean;
  onConfirm: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
}) {
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState("");
  const confirm = async () => {
    setWaiting(true);
    setProblem("");
    try {
      await props.onConfirm();
    } catch (error) {
      setProblem(messageOf(error));
      setWaiting(false);
    }
  };
  return (
    <Layer onDismiss={props.onClose}>
      <Sheet
        kind="form"
        title={props.title}
        onClose={props.onClose}
        actions={
          <>
            <Button onClick={props.onClose}>Cancel</Button>
            <Button
              kind={props.danger ? "danger" : "primary"}
              disabled={waiting}
              onClick={() => void confirm()}
            >
              {props.confirm}
            </Button>
          </>
        }
      >
        {problem ? <Banner kind="error">{problem}</Banner> : null}
        <p className="type-body m-[0]">{props.children}</p>
      </Sheet>
    </Layer>
  );
}

/** The admin's own token, as the page has it. */
export type GithubTokenState = {
  /** Undefined while it is read. */
  token: GithubToken | undefined;
  problem: string;
  setToken: (token: GithubToken) => void;
};

/**
 * Reads the state of the admin's own token once `ready`: the server asks
 * GitHub, which may take a while, so the reports are read first.
 */
export function useGithubToken(
  features: FeaturesInterface,
  ready: boolean,
): GithubTokenState {
  const [token, setToken] = useState<GithubToken>();
  const [problem, setProblem] = useState("");
  // A token that is saved meanwhile is newer than what the read answers.
  const newest = useRef(0);
  useEffect(() => {
    if (!ready) return;
    newest.current += 1;
    const mine = newest.current;
    setProblem("");
    features.readGithubToken().then(
      (read) => {
        if (mine === newest.current) setToken(read);
      },
      (error: unknown) => {
        if (mine === newest.current) setProblem(messageOf(error));
      },
    );
  }, [features, ready]);
  return {
    token,
    problem,
    setToken: (next) => {
      newest.current += 1;
      setProblem("");
      setToken(next);
    },
  };
}

/** The admin's own GitHub token: what is known of it, and adding or removing it. */
export function GithubTokenGroup(props: {
  features: FeaturesInterface;
  state: GithubTokenState;
  /** The sheet for a new token is open. The page can open it too. */
  adding: boolean;
  onAddingChange: (adding: boolean) => void;
}) {
  const { features, state, adding, onAddingChange } = props;
  const { token, problem, setToken } = state;
  const [removing, setRemoving] = useState(false);
  const words = token
    ? tokenWords(token)
    : {
        title: problem ? "Your token could not be read" : "Your token",
        description: problem || "Checking with GitHub",
      };
  const isSet = token !== undefined && token.check !== "not_set";
  return (
    <SettingsGroup heading="Your GitHub token">
      <List kind="inset">
        <Row
          title={words.title}
          description={words.description}
          wrapDescription
          end={
            token === undefined ? null : isSet ? (
              <>
                <Button
                  kind="quiet"
                  size="small"
                  onClick={() => onAddingChange(true)}
                >
                  Replace
                </Button>
                <Button
                  kind="quiet"
                  size="small"
                  onClick={() => setRemoving(true)}
                >
                  Remove
                </Button>
              </>
            ) : (
              <Button size="small" onClick={() => onAddingChange(true)}>
                Add token
              </Button>
            )
          }
        />
      </List>
      {adding && token ? (
        <TokenSheet
          repository={token.repository}
          replaces={isSet}
          onSave={async (typed) => {
            setToken(await features.saveGithubToken(typed));
            onAddingChange(false);
          }}
          onClose={() => onAddingChange(false)}
        />
      ) : null}
      {removing ? (
        <AskSheet
          title="Remove your token?"
          confirm="Remove"
          danger
          onConfirm={async () => {
            setToken(await features.removeGithubToken());
            setRemoving(false);
          }}
          onClose={() => setRemoving(false)}
        >
          You cannot send reports from here until you add a new one. The token
          still exists on GitHub: delete it there too.
        </AskSheet>
      ) : null}
    </SettingsGroup>
  );
}

/** A token was typed before the browser loaded the page again. */
export function wasTypingToken(): boolean {
  return keptTyped(TOKEN_FORM) === true;
}
