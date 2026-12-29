import type { Role } from "@heem/bridge";
import type { StoredAccent } from "@heem/screens";
import {
  Avatar,
  Banner,
  Button,
  Code,
  PageHead,
  Row,
  Segmented,
  SettingsGroup,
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
import {
  DIGEST_SENTENCE,
  type DigestChoice,
  DigestFields,
} from "../../digest/DigestFields";
import { keptTyped } from "../../typed/keptTyped";
import type { IssuedCode, PeopleApi, PersonDetail } from "./api";
import { ACCENT_FORMS, PersonAccentPage } from "./PersonAccentPage";
import { PersonNameLine } from "./PersonNameLine";

/** What the open sheet is for. */
type Open = { kind: "remove" } | { kind: "code"; issued: IssuedCode };

const PHOTO_TYPES = "image/jpeg,image/png,image/webp";

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : "Something went wrong.";
}

function timeOf(timestamp: number): string {
  return new Date(timestamp).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** A sheet over the whole panel: the dimmed layer fills the window. */
function Layer(props: { onDismiss: () => void; children: ReactNode }) {
  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={props.onDismiss}>{props.children}</SheetLayer>
    </div>
  );
}

export type PersonPageProps = {
  api: PeopleApi;
  /** The id of the person whose page this is. */
  person: string;
  /** The photo address, when the person has one. */
  photo?: string;
  /** Called after a name, role, removal or restore, so the list can be read again. */
  onChanged: () => void;
  /** Called after a photo was uploaded, so the photo can be fetched again. */
  onPhotoUploaded: (person: string) => void;
  /** What only the person themselves may change: given on their own page. */
  ownGroup?: ReactNode;
};

/** One person: their details, and what an admin may do with them. */
export function PersonPage(props: PersonPageProps) {
  const { api, person, photo, onChanged, onPhotoUploaded } = props;
  const [detail, setDetail] = useState<PersonDetail>();
  const [accent, setAccent] = useState<StoredAccent>();
  // The accent read has finished; until then the editor is not opened.
  const [accentRead, setAccentRead] = useState(false);
  // The accent could not be read: it is not shown as inherited and not edited.
  const [accentFailed, setAccentFailed] = useState(false);
  const [assistants, setAssistants] = useState<string[]>([]);
  const [digest, setDigest] = useState<DigestChoice>();
  const [editingAccent, setEditingAccent] = useState(false);
  const [problem, setProblem] = useState("");
  const [open, setOpen] = useState<Open | undefined>();
  const [working, setWorking] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);

  const load = useCallback(() => {
    api.getPerson(person).then(
      (found) => mounted.current && setDetail(found),
      (error: unknown) => mounted.current && setProblem(messageOf(error)),
    );
  }, [api, person]);

  // An answer that arrives after the page is gone is ignored.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    setDetail(undefined);
    setAccent(undefined);
    setAccentRead(false);
    setAccentFailed(false);
    setAssistants([]);
    setDigest(undefined);
    // After a reload an accent that is not saved is open again.
    setEditingAccent(keptTyped(ACCENT_FORMS + person) !== undefined);
    setProblem("");
    setOpen(undefined);
    load();
    // The assistants are a nicety: when they cannot be read, none show. An
    // accent that cannot be read shows as such and is not opened for editing.
    api.readAccent(person).then(
      (found) => {
        if (!mounted.current) return;
        setAccent(found);
        setAccentRead(true);
      },
      () => {
        if (!mounted.current) return;
        setAccentFailed(true);
        // A click on Accent before the read settled leaves the editor, not a blank page.
        setEditingAccent(false);
      },
    );
    api.listOwnedAssistants(person).then(
      (names) => mounted.current && setAssistants(names),
      () => undefined,
    );
    // The same for the digest: it is not offered while it cannot be read.
    api.readDigest(person).then(
      (found) => mounted.current && setDigest(found),
      () => undefined,
    );
  }, [api, person, load]);

  // `shared` runs after a success even when the page is gone (list and photo
  // refresh); `local` and the page's own state only while it is still open.
  const run = (
    job: () => Promise<void>,
    local?: () => void,
    shared?: () => void,
  ) => {
    setWorking(true);
    setProblem("");
    job().then(
      () => {
        shared?.();
        onChanged();
        if (!mounted.current) return;
        setWorking(false);
        local?.();
        load();
      },
      (error: unknown) => {
        if (!mounted.current) return;
        setWorking(false);
        setProblem(messageOf(error));
      },
    );
  };

  // A sign-in code is shown only while it can still be claimed (decision 1515).
  // The server does not say when one is claimed, so the sheet closes when the
  // code runs out. A hook, so it stays above the early returns.
  useEffect(() => {
    if (open?.kind !== "code") return;
    const timer = setTimeout(
      () => setOpen(undefined),
      Math.max(0, open.issued.validUntil - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [open]);

  if (!detail) {
    return problem ? <Banner kind="error">{problem}</Banner> : null;
  }
  const { name, role, removed } = detail;
  const roleWord = role === "admin" ? "Admin" : "Member";
  const count = detail.devices.length;

  if (editingAccent) {
    // Wait for the accent read, so the editor starts from what is saved.
    if (!accentRead) return null;
    return (
      <PersonAccentPage
        api={api}
        person={person}
        name={name}
        current={accent}
        onBack={() => setEditingAccent(false)}
        onSaved={(saved) => {
          setAccent(saved);
          setEditingAccent(false);
        }}
      />
    );
  }

  const upload = (file: File | undefined) => {
    if (!file) return;
    run(
      () => api.uploadPhoto(person, file),
      undefined,
      () => onPhotoUploaded(person),
    );
  };

  const giveCode = () => {
    setWorking(true);
    setProblem("");
    api.issueSignInCode(detail.email).then(
      (issued) => {
        if (!mounted.current) return;
        setWorking(false);
        setOpen({ kind: "code", issued });
      },
      (error: unknown) => {
        if (!mounted.current) return;
        setWorking(false);
        setProblem(messageOf(error));
      },
    );
  };

  return (
    <>
      <PageHead
        path={["People", name]}
        leading={
          <Avatar size={64} name={name} photo={photo}>
            {name.slice(0, 1).toUpperCase()}
          </Avatar>
        }
        title={name}
        sentence={roleWord}
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
      {removed ? (
        <Banner
          action={
            <Button
              kind="primary"
              size="small"
              disabled={working}
              onClick={() => run(() => api.restore(person))}
            >
              Restore
            </Button>
          }
        >
          Removed
        </Banner>
      ) : null}
      <SettingsGroup
        heading="Person"
        sentence="A person is marked by a ring in their accent, with their photo or their initial."
      >
        <PersonNameLine
          person={person}
          savedName={detail.savedName}
          standIn={detail.email.split("@")[0] ?? ""}
          readOnly={removed}
          onSave={async (next) => {
            await api.setName(person, next);
            onChanged();
            const found = await api.getPerson(person);
            if (mounted.current) setDetail(found);
          }}
        />
        <Row
          title="Photo"
          description={photo ? "Set" : "None, the initial is shown"}
          end={
            <>
              <input
                ref={fileInput}
                type="file"
                hidden
                accept={PHOTO_TYPES}
                data-testid="photo-input"
                onChange={(event) => {
                  upload(event.target.files?.[0]);
                  event.target.value = "";
                }}
              />
              <Button
                kind="quiet"
                disabled={working}
                onClick={() => fileInput.current?.click()}
              >
                Upload photo
              </Button>
            </>
          }
        />
        <Row title="Email" description={detail.email} />
        <Row
          title="Role"
          end={
            <Segmented
              disabled={working || removed}
              value={role}
              onValueChange={(next) =>
                run(() => api.setRole(person, next as Role))
              }
              options={[
                { value: "member", label: "Member" },
                { value: "admin", label: "Admin" },
              ]}
            />
          }
        />
        <Row
          title="Accent"
          description={
            accentFailed
              ? "Could not be read"
              : accent
                ? accent.name === "own"
                  ? "Their own colours"
                  : accent.name.charAt(0).toUpperCase() + accent.name.slice(1)
                : "Follows the household"
          }
          onClick={
            removed || accentFailed ? undefined : () => setEditingAccent(true)
          }
        />
        <Row
          title="Devices"
          description={`${count} ${count === 1 ? "device" : "devices"}`}
        />
        <Row
          title="Assistants"
          description={assistants.length > 0 ? assistants.join(", ") : "None"}
        />
        <Row
          title="What assistants know about them"
          description={`${detail.knownThingsCount} ${detail.knownThingsCount === 1 ? "thing" : "things"}. The list itself is on their own page.`}
          wrapDescription
        />
        {/* Provisional: an admin gives a sign-in code from the person's page (Q2). */}
        {removed ? null : (
          <Row
            title="Give a sign-in code"
            description="For a person who cannot get the mailed code."
            onClick={giveCode}
            disabled={working}
          />
        )}
      </SettingsGroup>
      {digest && !removed ? (
        <SettingsGroup heading="Digest email" sentence={DIGEST_SENTENCE}>
          <DigestFields
            choice={digest}
            disabled={working}
            onChange={(change) =>
              run(
                () => api.writeDigest(person, change),
                () => setDigest({ ...digest, ...change }),
              )
            }
          />
        </SettingsGroup>
      ) : null}
      {props.ownGroup}
      {/* Provisional: removing is a sheet with Cancel and Remove, not a typed word (Q1). */}
      {removed ? null : (
        <SettingsGroup heading="Remove">
          <Row
            danger
            title="Remove this person"
            description="Takes them out of the household. An admin can restore them."
            onClick={() => setOpen({ kind: "remove" })}
          />
        </SettingsGroup>
      )}
      {open?.kind === "remove" ? (
        <Layer onDismiss={() => setOpen(undefined)}>
          <Sheet
            kind="form"
            title={`Remove ${name}?`}
            onClose={() => setOpen(undefined)}
            actions={
              <>
                <Button onClick={() => setOpen(undefined)}>Cancel</Button>
                <Button
                  kind="danger"
                  disabled={working}
                  onClick={() =>
                    run(
                      () => api.remove(person),
                      () => setOpen(undefined),
                    )
                  }
                >
                  Remove
                </Button>
              </>
            }
          >
            <p className="type-body m-[0]">
              Takes them out of the household. An admin can restore them.
            </p>
          </Sheet>
        </Layer>
      ) : null}
      {open?.kind === "code" ? (
        <Layer onDismiss={() => setOpen(undefined)}>
          <Sheet
            kind="form"
            title={`Sign-in code for ${name}`}
            onClose={() => setOpen(undefined)}
            actions={<Button onClick={() => setOpen(undefined)}>Done</Button>}
          >
            <Code
              readOnly
              aria-label="Sign-in code"
              length={open.issued.code.length}
              value={open.issued.code}
            />
            <p className="type-body m-[0]">
              Valid until {timeOf(open.issued.validUntil)}
            </p>
          </Sheet>
        </Layer>
      ) : null}
    </>
  );
}
