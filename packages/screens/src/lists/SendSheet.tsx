import { Desktop } from "@heem/assets/icons";
import type {
  Bridge,
  ClipboardSendTarget,
  ListsSendTargets,
} from "@heem/bridge";
import { EmptyLine, Icon, List, Row, Sheet, SheetLayer } from "@heem/ui";
import { useEffect, useState } from "react";

export type SendSheetProps = {
  bridge: Bridge;
  /** The list to send; none keeps the sheet closed. */
  listId: string | undefined;
  onClose: () => void;
};

/** "Send to a device": the person's other devices; a touch on one sends the list there. */
export function SendSheet({ bridge, listId, onClose }: SendSheetProps) {
  const [devices, setDevices] = useState<ClipboardSendTarget[] | undefined>();
  useEffect(() => {
    if (!listId) return;
    let live = true;
    setDevices(undefined);
    bridge
      .request("lists.send_targets_read", { list_id: listId })
      .then((envelope) => {
        if (live && envelope.type === "lists.send_targets") {
          setDevices((envelope.body as ListsSendTargets).devices);
        }
      })
      .catch(() => {
        if (live) setDevices([]);
      });
    return () => {
      live = false;
    };
  }, [bridge, listId]);
  return (
    <SheetLayer open={listId !== undefined} onDismiss={onClose}>
      <Sheet title="Send to a device" onClose={onClose}>
        {devices === undefined ? null : devices.length === 0 ? (
          <EmptyLine className="p-[0]!">No other device is online.</EmptyLine>
        ) : (
          <List kind="plain">
            {devices.map((device) => (
              <Row
                key={device.device_id}
                leading={<Icon icon={Desktop} />}
                title={device.device_name}
                onClick={() => {
                  if (!listId) return;
                  bridge.send("lists.send", {
                    list_id: listId,
                    device_id: device.device_id,
                  });
                  onClose();
                }}
              />
            ))}
          </List>
        )}
      </Sheet>
    </SheetLayer>
  );
}
