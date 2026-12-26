// The Overview before and after refused changes are kept, side by side, for
// screenshots. Open `refused.html`.

import { HeemIconProvider } from "@heem/assets/icons";
import type { DeviceRefusedChange } from "@heem/bridge";
import { Backdrop } from "@heem/ui";
import { createRoot } from "react-dom/client";
import { OverviewScreen } from "../src";
import "./styles.css";

const now = Date.now();

const refused: DeviceRefusedChange[] = [
  {
    change_id: "milk",
    refused_at: now - 2 * 60_000,
    record_kind: "list_item",
    record_name: "Milk",
    refusal: "changed_first",
    yours: { type: "text", text: "Milk, 2 litres" },
    stands: { type: "text", text: "Milk, 1 litre" },
    changed_first_by: "sam",
    can_use_mine: true,
  },
  {
    change_id: "bread",
    refused_at: now - 9 * 60_000,
    record_kind: "list_item",
    record_name: "Bread",
    refusal: "changed_first",
    yours: { type: "text", text: "Brown bread" },
    stands: { type: "removed" },
    changed_first_by: "sam",
    can_use_mine: true,
  },
  {
    change_id: "plan",
    refused_at: now - 3 * 3_600_000,
    record_kind: "list",
    record_name: "Holiday",
    refusal: "not_allowed",
    yours: { type: "text", text: "Holiday in June" },
    can_use_mine: false,
  },
];

function Side({
  title,
  changes,
}: {
  title: string;
  changes: DeviceRefusedChange[];
}) {
  return (
    <div className="flex min-w-[0] flex-col gap-2">
      <span className="type-title px-4">{title}</span>
      <OverviewScreen
        notifications={[]}
        assistantName="Juno"
        onTalk={() => {}}
        widthClass="wide"
        personId="ian"
        now={now}
        refused={{
          changes,
          nameOf: () => "Sam",
          onKeep: () => {},
          onUseMine: () => {},
        }}
      />
    </div>
  );
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <HeemIconProvider>
    <Backdrop className="py-6">
      <div className="grid w-[1240px] grid-cols-2 items-start gap-4">
        <Side title="Before: what you wrote is gone" changes={[]} />
        <Side title="After: you choose" changes={refused} />
      </div>
    </Backdrop>
  </HeemIconProvider>,
);
