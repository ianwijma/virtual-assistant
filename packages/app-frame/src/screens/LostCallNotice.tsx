import { useQuiet } from "@heem/screens";
import { Banner, Button } from "@heem/ui";

/**
 * A call ended because its connection was lost (decision 2732). Nothing while
 * the screens say that home cannot be reached: that comes first.
 */
export function LostCallNotice(props: {
  /** At the touch itself, which the browser may want before it plays. */
  onCallAgain: () => void;
}) {
  if (useQuiet().away) return null;
  return (
    <Banner
      kind="warning"
      action={
        <Button size="small" onClick={props.onCallAgain}>
          Call again
        </Button>
      }
    >
      The call ended because the connection was lost.
    </Banner>
  );
}
