import type { Bridge } from "@heem/bridge";
import { OWN_SETTINGS, PROFILE } from "./destinations";
import { OwnSettingsPage } from "./OwnSettingsPage";
import { ProfilePage } from "./ProfilePage";

/** The page of a member's destination, for the frame's third column. */
export function MemberPage(props: {
  bridge: Bridge;
  person: string;
  destination: string;
}) {
  const { bridge, person, destination } = props;
  if (destination === PROFILE) {
    return <ProfilePage bridge={bridge} person={person} />;
  }
  if (destination === OWN_SETTINGS) {
    return <OwnSettingsPage bridge={bridge} person={person} />;
  }
  return null;
}
