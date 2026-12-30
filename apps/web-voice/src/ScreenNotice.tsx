import { Banner, Button } from "@heem/ui";

/** The browser does not keep the screen of a household page on (decision 2747). */
export function ScreenNotice(props: { onOk: () => void }) {
  return (
    <Banner
      kind="warning"
      action={
        <Button size="small" onClick={props.onOk}>
          OK
        </Button>
      }
    >
      This screen may turn off by itself. Set its screen timeout to never in the
      settings of this device.
    </Banner>
  );
}
