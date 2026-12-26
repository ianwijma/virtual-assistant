// @vitest-environment jsdom
import type { DeviceRefusedChange } from "@heem/bridge";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { fakeCore } from "../quiet/fakeCore";
import { OverviewScreen } from "./OverviewScreen";
import { refusedWords } from "./refusedWords";
import { useRefusedChanges } from "./useRefusedChanges";

// jsdom has no media queries.
window.matchMedia = (query) =>
  ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }) as unknown as MediaQueryList;

afterEach(cleanup);

const now = new Date(2026, 11, 26, 12, 0).getTime();

function refused(overrides: Partial<DeviceRefusedChange>): DeviceRefusedChange {
  return {
    change_id: "c1",
    refused_at: now - 120_000,
    record_kind: "list_item",
    record_name: "Milk",
    refusal: "changed_first",
    yours: { type: "text", text: "2 litres" },
    stands: { type: "text", text: "1 litre" },
    changed_first_by: "sam",
    can_use_mine: true,
    ...overrides,
  };
}

test("the words of a card name both values, and only what differs of a timer", () => {
  expect(refusedWords(refused({}), now)).toMatchObject({
    recordName: "Milk",
    yours: "2 litres",
    stands: "1 litre",
  });
  const alarm = refusedWords(
    refused({
      record_kind: "timer",
      record_name: undefined,
      yours: {
        type: "timer",
        timer: { minute_of_day: 420, due_date: "2026-12-27" },
      },
      stands: {
        type: "timer",
        timer: { minute_of_day: 450, due_date: "2026-12-27" },
      },
    }),
    now,
  );
  expect(alarm).toMatchObject({
    recordName: "A timer",
    yours: "07:00",
    stands: "07:30",
  });
  const setting = refused({
    record_kind: "setting",
    record_name: undefined,
    setting_key: "density",
    yours: { type: "setting", setting_value: "roomy" },
    stands: { type: "setting", setting_value: "compact" },
  });
  expect(
    refusedWords(setting, now, (_, value) => ({
      name: "Density",
      value: String(value),
    })),
  ).toMatchObject({ recordName: "Density", yours: "roomy", stands: "compact" });
  expect(refusedWords(setting, now)).toMatchObject({
    recordName: "A setting",
    yours: "Your choice",
    stands: "Another choice",
  });
});

function Overview({ core }: { core: ReturnType<typeof fakeCore> }) {
  const { changes, failed, keep, useMine } = useRefusedChanges(core.bridge);
  return (
    <OverviewScreen
      notifications={[]}
      assistantName="Juno"
      onTalk={() => {}}
      widthClass="wide"
      personId="ian"
      now={now}
      notice={failed ? "failed" : undefined}
      refused={{
        changes,
        nameOf: (id) => (id === "sam" ? "Sam" : undefined),
        onKeep: keep,
        onUseMine: useMine,
      }}
    />
  );
}

test("the person chooses on the card, and a choice that failed is said", async () => {
  const asked: [string, unknown][] = [];
  const answer = (type: string, settled: boolean) => (body: unknown) => {
    asked.push([type, body]);
    return { settled };
  };
  const core = fakeCore({
    "device_copy.refused_change_dismiss": answer("dismiss", true),
    "device_copy.refused_change_use_mine": answer("use mine", false),
  });
  render(<Overview core={core} />);
  await core.refuse([refused({})]);
  screen.getByText("Milk was not changed");
  screen.getByText("Sam changed it first, so Sam’s value stands.");
  await act(async () => screen.getByText("Use mine").click());
  screen.getByText("failed");
  await act(async () => screen.getByText("Keep Sam’s").click());
  expect(screen.queryByText("failed")).toBeNull();
  expect(asked).toEqual([
    ["use mine", { change_id: "c1" }],
    ["dismiss", { change_id: "c1" }],
  ]);
  await core.refuse([]);
  expect(screen.queryByText("Milk was not changed")).toBeNull();
});

test("without the right only the own value and Dismiss are shown", async () => {
  const core = fakeCore();
  render(<Overview core={core} />);
  await core.refuse([
    refused({
      refusal: "not_allowed",
      stands: undefined,
      changed_first_by: undefined,
      can_use_mine: false,
    }),
  ]);
  screen.getByText("You may no longer change this list.");
  screen.getByText("2 litres");
  screen.getByText("Dismiss");
  expect(screen.queryByText("Stands")).toBeNull();
  expect(screen.queryByText("Use mine")).toBeNull();
});
