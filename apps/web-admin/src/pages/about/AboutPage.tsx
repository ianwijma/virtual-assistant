import { type LicenceList, LicencesScreen, PageHead } from "@heem/ui";
import { useEffect, useState } from "react";
import { loadLicenceList } from "./licenceList";

/** About: the Licences screen, with the list read when the page opens. */
export function AboutPage(props: {
  /** For the tests; the panel reads the generated file. */
  load?: () => Promise<LicenceList | null>;
}) {
  const { load = loadLicenceList } = props;
  const [licenceList, setLicenceList] = useState<LicenceList | null>();

  useEffect(() => {
    let current = true;
    load().then((list) => {
      if (current) setLicenceList(list);
    });
    return () => {
      current = false;
    };
  }, [load]);

  return (
    <div className="flex min-h-[0] flex-1 flex-col gap-4">
      <PageHead title="About" />
      {licenceList === undefined ? null : (
        <LicencesScreen
          licenceList={licenceList}
          className="min-h-[24rem] flex-1"
        />
      )}
    </div>
  );
}
