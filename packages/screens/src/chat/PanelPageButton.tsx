import { ArrowSquareOut } from "@heem/assets/icons";
import { Banner, Button } from "@heem/ui";
import { useState } from "react";

/** Opens a page of the admin panel, and gives why that failed. */
export type OpenPanelPage = (
  pageAddress: string,
) => Promise<string | undefined>;

/** Under an answer about Heem itself: opens the page the answer is about. */
export function PanelPageButton(props: {
  pageName: string;
  pageAddress: string;
  onOpen: OpenPanelPage;
}) {
  const { pageName, pageAddress, onOpen } = props;
  const [opening, setOpening] = useState(false);
  const [problem, setProblem] = useState<string>();
  return (
    <div className="flex flex-col items-start gap-2">
      <Button
        icon={<ArrowSquareOut />}
        waiting={opening}
        onClick={() => {
          setOpening(true);
          setProblem(undefined);
          void onOpen(pageAddress).then((failed) => {
            setOpening(false);
            setProblem(failed);
          });
        }}
      >
        {`Open ${pageName}`}
      </Button>
      {problem ? <Banner kind="error">{problem}</Banner> : null}
    </div>
  );
}
