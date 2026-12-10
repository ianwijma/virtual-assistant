import { Plus } from "@heem/assets/icons";
import {
  Banner,
  Button,
  EmptyLine,
  Field,
  List,
  PageHead,
  Row,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import type { VaultApi } from "./api";

/** What the open sheet is for: a new secret, a new value for one, or removing one. */
type Open =
  | { kind: "add" }
  | { kind: "replace"; secretName: string }
  | { kind: "remove"; secretName: string };

/** A sheet over the whole panel: the dimmed layer fills the window. */
function Layer(props: { onDismiss: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={props.onDismiss}>{props.children}</SheetLayer>
    </div>
  );
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

/** The vault: the names of the stored secrets. A value is never shown back. */
export function VaultPage(props: { api: VaultApi }) {
  const { api } = props;
  const [names, setNames] = useState<string[]>([]);
  const [loadProblem, setLoadProblem] = useState("");
  const [open, setOpen] = useState<Open | undefined>();
  const [typedName, setTypedName] = useState("");
  const [typedValue, setTypedValue] = useState("");
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState("");

  const reload = useCallback(() => {
    api.listNames().then(
      (listed) => {
        setNames(listed);
        setLoadProblem("");
      },
      (error: unknown) => setLoadProblem(messageOf(error)),
    );
  }, [api]);

  useEffect(() => {
    reload();
  }, [reload]);

  // Closing always clears what was typed, the value above all.
  const close = () => {
    setOpen(undefined);
    setTypedName("");
    setTypedValue("");
    setProblem("");
  };

  const begin = (next: Open) => {
    setTypedName("");
    setTypedValue("");
    setProblem("");
    setOpen(next);
  };

  const send = (work: Promise<void>) => {
    setSending(true);
    setProblem("");
    work.then(
      () => {
        setSending(false);
        close();
        reload();
      },
      (error: unknown) => {
        setSending(false);
        setProblem(messageOf(error));
      },
    );
  };

  const save = () => {
    if (open === undefined || open.kind === "remove") return;
    const secretName = open.kind === "add" ? typedName : open.secretName;
    send(api.setSecret(secretName, typedValue));
  };

  const remove = () => {
    if (open?.kind !== "remove") return;
    send(api.removeSecret(open.secretName));
  };

  const cannotSave =
    sending ||
    typedValue === "" ||
    (open?.kind === "add" && typedName.trim() === "");

  return (
    <>
      <PageHead
        title="Vault"
        sentence="The secrets the server uses, such as an AI provider's key. A stored secret is never shown again."
      />
      {loadProblem ? <Banner kind="error">{loadProblem}</Banner> : null}
      <List kind="inset">
        {names.length === 0 ? (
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
                  <Button
                    kind="quiet"
                    onClick={() => begin({ kind: "remove", secretName })}
                  >
                    Remove
                  </Button>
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
            actions={
              <>
                <Button onClick={close}>Cancel</Button>
                <Button kind="primary" disabled={cannotSave} onClick={save}>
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
                value={typedName}
                onValueChange={setTypedName}
              />
            ) : null}
            <Field
              label="Value"
              type="password"
              autoComplete="off"
              value={typedValue}
              onValueChange={setTypedValue}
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
