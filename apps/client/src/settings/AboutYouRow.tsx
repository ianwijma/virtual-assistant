import { ArrowSquareOut } from "@heem/assets/icons";
import { Banner, Icon, Row } from "@heem/ui";
import { useState } from "react";

/** The words of the row, for the row itself and for a search. */
export const aboutYouWords = {
  title: "What assistants know about you",
  description: "Opens your page in the admin panel.",
};

/**
 * Opens the page "About you" of the admin panel in the browser. `onOpen` gives
 * why that did not work, or nothing.
 */
export function AboutYouRow(props: {
  onOpen: () => Promise<string | undefined>;
}) {
  const [opening, setOpening] = useState(false);
  const [problem, setProblem] = useState<string>();
  return (
    <>
      <Row
        title={aboutYouWords.title}
        description={aboutYouWords.description}
        disabled={opening}
        end={<Icon icon={ArrowSquareOut} small />}
        onClick={() => {
          setOpening(true);
          setProblem(undefined);
          void props.onOpen().then((failed) => {
            setOpening(false);
            setProblem(failed);
          });
        }}
      />
      {problem ? <Banner kind="error">{problem}</Banner> : null}
    </>
  );
}
