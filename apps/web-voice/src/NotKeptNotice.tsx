import { Banner, Button } from "@heem/ui";

/**
 * The browser did not keep the switch for the wake word. It holds on this page,
 * and would be as before on the next.
 */
export function NotKeptNotice(props: { onTryAgain: () => void }) {
  return (
    <Banner
      kind="error"
      action={
        <Button size="small" onClick={props.onTryAgain}>
          Try again
        </Button>
      }
    >
      Your changes were not saved.
    </Banner>
  );
}
