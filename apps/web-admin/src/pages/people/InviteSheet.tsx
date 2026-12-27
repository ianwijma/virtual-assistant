import type { Role } from "@heem/bridge";
import {
  Banner,
  Button,
  changedNames,
  Field,
  Label,
  Segmented,
  Sheet,
  SheetLayer,
} from "@heem/ui";
import { useState } from "react";
import { keptTyped } from "../../typed/keptTyped";
import { useKeptWhileOpen } from "../../typed/useTyped";
import type { PeopleApi } from "./api";

/** The name of what is typed here, kept for the tab. */
export const INVITE_FORM = "panel/people/invite";

/** The sheet that invites a person by email. */
export function InviteSheet(props: {
  api: PeopleApi;
  onClose: () => void;
  /** Called after the invite went out, so the list can be read again. */
  onInvited: (person: string) => void;
}) {
  const { api, onClose, onInvited } = props;
  const [kept] = useState(() =>
    keptTyped<{ email: string; role: Role }>(INVITE_FORM),
  );
  const [email, setEmail] = useState(kept?.email ?? "");
  const [role, setRole] = useState<Role>(kept?.role ?? "member");
  useKeptWhileOpen(INVITE_FORM, email === "" ? undefined : { email, role });
  const [sending, setSending] = useState(false);
  const [problem, setProblem] = useState("");

  const send = () => {
    setSending(true);
    setProblem("");
    api.invite(email.trim(), role).then(
      (person) => {
        onInvited(person);
        onClose();
      },
      (error: unknown) => {
        setSending(false);
        setProblem(
          error instanceof Error ? error.message : "Something went wrong.",
        );
      },
    );
  };

  return (
    <div className="fixed inset-[0px] z-[10]">
      <SheetLayer onDismiss={onClose}>
        <Sheet
          kind="form"
          title="Invite a person"
          onClose={onClose}
          unsaved={changedNames(
            { "Email address": "", Role: "member" },
            { "Email address": email, Role: role },
          )}
          save={sending ? "running" : problem ? "failed" : undefined}
        >
          {problem ? <Banner kind="error">{problem}</Banner> : null}
          <Field
            label="Email address"
            type="email"
            placeholder="name@example.org"
            autoComplete="off"
            disabled={sending}
            value={email}
            onValueChange={setEmail}
          />
          <div className="flex flex-col gap-1">
            <Label>Role</Label>
            <Segmented
              block
              disabled={sending}
              value={role}
              onValueChange={(next) => setRole(next as Role)}
              options={[
                { value: "member", label: "Member" },
                { value: "admin", label: "Admin" },
              ]}
            />
          </div>
          <Button
            kind="primary"
            block
            waiting={sending}
            disabled={email.trim() === ""}
            onClick={send}
          >
            Send invite
          </Button>
        </Sheet>
      </SheetLayer>
    </div>
  );
}
