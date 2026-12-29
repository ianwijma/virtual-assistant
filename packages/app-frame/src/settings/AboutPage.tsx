import { type LicenceList, LicencesScreen } from "@heem/ui";
import { useEffect, useState } from "react";
import { loadLicenceList } from "./licenceList";

/**
 * The About page: the Licences screen. It is loaded on its own, and the list
 * is read when the page opens. A list that cannot be read shows the screen's
 * own "not part of this build" line.
 */
export default function AboutPage({ className }: { className?: string }) {
  const [state, setState] = useState<
    { kind: "loading" } | { kind: "done"; list: LicenceList | null }
  >({ kind: "loading" });

  useEffect(() => {
    let current = true;
    loadLicenceList().then(
      (list) => current && setState({ kind: "done", list }),
      () => current && setState({ kind: "done", list: null }),
    );
    return () => {
      current = false;
    };
  }, []);

  if (state.kind === "loading") return null;
  return <LicencesScreen licenceList={state.list} className={className} />;
}
