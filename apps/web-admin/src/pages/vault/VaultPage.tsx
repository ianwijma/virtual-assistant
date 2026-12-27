import { Plus } from "@heem/assets/icons";
import {
  Banner,
  Button,
  changedNames,
  EmptyLine,
  Field,
  List,
  PageHead,
  Row,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import type { VaultApi } from "./api";
import { type Draft, emptyDraft, failed, submit } from "./draft";

/** What the open sheet is for: a new secret, a new value for one, or removing one. */
type Open =
  | { kind: "add" }
  | { kind: "replace"; secretName: string }
  | { kind: "remove"; secretName: string };

/** The name of what is typed here, kept for the tab. */
export const VAULT_FORM = "panel/vault";

/** What is kept of the open sheet: of a value only that one was typed. */
type KeptSheet = { open: Open; typedName: string; valueTyped: boolean };

/** A sheet over the whole panel: the dimmed layer fills the window. */
function Layer(props: { onDismiss: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={props.onDismiss}>{props.children}</SheetLayer>
    </div>
  );
}

/**
 * An admin's GitHub token: here it is only replaced. Its owner removes it on the
 * Feedback page, and the server refuses anyone else.
 */
const isGithubToken = (secretName: string) =>
  secretName.startsWith("github_token_");

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** The vault: the names of the stored secrets. A value is never shown back. */
export function VaultPage(props: { api: VaultApi }) {
  const { api } = props;
  const [names, setNames] = useState<string[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [loadProblem, setLoadProblem] = useState("");
  // What the browser threw away with the page is put back. A value never is.
  const [kept] = useState(() => keptTyped<KeptSheet>(VAULT_FORM));
  const [open, setOpen] = useState<Open | undefined>(kept?.open);
  const [draft, setDraft] = useState<Draft>({
    ...emptyDraft,
    typedName: kept?.typedName ?? "",
  });
  const [valueLost, setValueLost] = useState(kept?.valueTyped ?? false);
  const { typedName, typedValue, problem } = draft;
  const sending = draft.waiting;
  const valueTyped = typedValue !== "" || valueLost;
  useKeptWhileOpen(
    VAULT_FORM,
    open && open.kind !== "remove" && (typedName !== "" || valueTyped)
      ? ({ open, typedName, valueTyped } satisfies KeptSheet)
      : undefined,
  );
  // Which sheet is open now, and which list request is the newest.
  const sheetId = useRef(0);
  const listId = useRef(0);

  const reload = useCallback(() => {
    listId.current += 1;
    const mine = listId.current;
    api.listNames().then(
      (listed) => {
        if (mine !== listId.current) return;
        setNames(listed);
        setLoaded(true);
        setLoadProblem("");
      },
      (error: unknown) => {
        if (mine !== listId.current) return;
        setLoadProblem(messageOf(error));
      },
    );
  }, [api]);

  useEffect(() => {
    reload();
  }, [reload]);

  // Closing always clears what was typed, the value above all.
  const close = () => {
    sheetId.current += 1;
    setOpen(undefined);
    setDraft(emptyDraft);
    setValueLost(false);
  };

  const begin = (next: Open) => {
    sheetId.current += 1;
    setDraft(emptyDraft);
    setOpen(next);
  };

  const send = (start: (secretValue: string) => Promise<void>) => {
    const mine = sheetId.current;
    const sent = submit(draft);
    setDraft(sent.draft);
    start(sent.secretValue).then(
      () => {
        if (mine !== sheetId.current) {
          reload();
          return;
        }
        close();
        reload();
      },
      (error: unknown) => {
        if (mine !== sheetId.current) return;
        setDraft((current) => failed(current, messageOf(error)));
      },
    );
  };

  const save = () => {
    if (open === undefined || open.kind === "remove") return;
    const secretName = open.kind === "add" ? typedName : open.secretName;
    send((secretValue) => api.setSecret(secretName, secretValue));
  };

  const remove = () => {
    if (open?.kind !== "remove") return;
    const { secretName } = open;
    send(() => api.removeSecret(secretName));
  };

  // While it is sent the value is gone from the field already.
  const cannotSave =
    !sending &&
    (typedValue === "" || (open?.kind === "add" && typedName.trim() === ""));

  return (
    <>
      <PageHead
        title="Vault"
        sentence="The secrets the server uses, such as an AI provider's key. A stored secret is never shown again."
      />
      {loadProblem ? <Banner kind="error">{loadProblem}</Banner> : null}
      <List kind="inset">
        {!loaded || (loadProblem && names.length === 0) ? (
          <EmptyLine>
            {loadProblem
              ? "The secrets could not be loaded."
              : "Loading the secrets."}
          </EmptyLine>
        ) : names.length === 0 ? (
          <EmptyLine>No secrets are stored.</EmptyLine>
        ) : (
          names.map((secretName) => (
            <Row
              key={secretName}
              title={secretName}
              end={
                <>
                  <Button
                    kind="quiet"
                    onClick={() => begin({ kind: "replace", secretName })}
                  >
                    Replace
                  </Button>
                  {isGithubToken(secretName) ? null : (
                    <Button
                      kind="quiet"
                      onClick={() => begin({ kind: "remove", secretName })}
                    >
                      Remove
                    </Button>
                  )}
                </>
              }
            />
          ))
        )}
      </List>
      <Button
        kind="quiet"
        icon={<Plus />}
        className="self-start"
        onClick={() => begin({ kind: "add" })}
      >
        Add a secret
      </Button>
      {open?.kind === "add" || open?.kind === "replace" ? (
        <Layer onDismiss={close}>
          <Sheet
            kind="form"
            title={
              open.kind === "add"
                ? "Add a secret"
                : `Replace ${open.secretName}`
            }
            onClose={close}
            unsaved={changedNames(
              { Name: "", Value: "" },
              { Name: typedName, Value: typedValue },
            )}
            save={sending ? "running" : problem ? "failed" : undefined}
            actions={
              <>
                <Button onClick={close}>Cancel</Button>
                <Button
                  kind="primary"
                  disabled={cannotSave}
                  waiting={sending}
                  onClick={save}
                >
                  Save
                </Button>
              </>
            }
          >
            {problem ? <Banner kind="error">{problem}</Banner> : null}
            {open.kind === "add" ? (
              <Field
                label="Name"
                type="text"
                autoComplete="off"
                disabled={sending}
                value={typedName}
                onValueChange={(typed) =>
                  setDraft((current) => ({ ...current, typedName: typed }))
                }
              />
            ) : null}
            <Field
              label="Value"
              type="password"
              autoComplete="off"
              disabled={sending}
              value={typedValue}
              message={valueLost ? "Type the value again." : undefined}
              onValueChange={(typed) => {
                setValueLost(false);
                setDraft((current) => ({ ...current, typedValue: typed }));
              }}
            />
          </Sheet>
        </Layer>
      ) : null}
      {open?.kind === "remove" ? (
        <Layer onDismiss={close}>
          <Sheet
            kind="form"
            title={`Remove ${open.secretName}?`}
            onClose={close}
            actions={
              <>
                <Button onClick={close}>Cancel</Button>
                <Button kind="danger" disabled={sending} onClick={remove}>
                  Remove
                </Button>
              </>
            }
          >
            {problem ? <Banner kind="error">{problem}</Banner> : null}
            <p className="type-body m-[0]">
              Anything that uses this secret stops working until it is set
              again.
            </p>
          </Sheet>
        </Layer>
      ) : null}
    </>
  );
}
