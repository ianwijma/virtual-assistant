import type { Bridge, PersonRecord } from "@heem/bridge";
import { Avatar, Banner, Path, Row, SettingsGroup } from "@heem/ui";
import { useEffect, useState } from "react";
import { GoogleAccountsGroup } from "../people/GoogleAccountsGroup";
import { PersonNameLine } from "../people/PersonNameLine";
import { PROFILE } from "./destinations";
import { getOwnPerson, nameOf, setPersonName } from "./memberCalls";

/**
 * A member's own page: the person page an admin sees, for themselves only,
 * read with `people.get`. They set their own name; the role is shown
 * read-only. The photo is not fetched yet: its address needs the sign-in,
 * which only the core holds.
 */
export function ProfilePage(props: { bridge: Bridge; person: string }) {
  const { bridge, person } = props;
  const [record, setRecord] = useState<PersonRecord>();
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let current = true;
    getOwnPerson(bridge, person).then(
      (found) => current && setRecord(found),
      (error: Error) => current && setProblem(error.message),
    );
    return () => {
      current = false;
    };
  }, [bridge, person]);

  if (problem) return <Banner kind="error">{problem}</Banner>;
  if (!record) return null;
  const name = nameOf(record);
  return (
    <>
      <Path parts={[PROFILE]} />
      <div className="flex items-center gap-4">
        <Avatar size={64} name={name}>
          {name.slice(0, 1).toUpperCase()}
        </Avatar>
        <h1 className="type-title">{name}</h1>
      </div>
      <SettingsGroup heading="Person">
        <PersonNameLine
          person={person}
          savedName={record.name ?? ""}
          standIn={record.email.split("@")[0] ?? ""}
          onSave={async (next) =>
            setRecord(await setPersonName(bridge, person, next))
          }
        />
        <Row title="Email" description={record.email} />
        <Row
          title="Role"
          description={record.role === "admin" ? "Admin" : "Member"}
        />
      </SettingsGroup>
      <GoogleAccountsGroup bridge={bridge} />
    </>
  );
}
