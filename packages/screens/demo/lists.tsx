// The lists area with a fake bridge that holds the board's sample lists, for
// screenshots. Open `lists.html`; `?scheme=dark` for the dark scheme, `?empty=1`
// for no lists, `?open=<list id>` for an open list, `?offline=1` for no link to
// home, `?as=sam` for the person a list is shared with, and with `&ended=1` after
// its owner stopped. The fake bridge keeps the lists and applies every write.

import { HeemIconProvider } from "@heem/assets/icons";
import type { Bridge, Envelope, HouseholdList, Messages } from "@heem/bridge";
import { ReducedMotionProvider } from "@heem/ui";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { bundledLayouts } from "../layouts";
import { AppLayout, ListsArea, screenAreas, useWidthClass } from "../src";
import { answeringWrites } from "./answeringWrites";
import "./styles.css";

const params = new URLSearchParams(location.search);
const asSam = params.get("as") === "sam";

const people = [
  { person_id: "alex", name: "Alex", accent: "tide", has_photo: false },
  { person_id: "sam", name: "Sam", accent: "ember", has_photo: false },
  { person_id: "jo", name: "Jo", accent: "moss", has_photo: false },
];

let counter = 100;
const id = (prefix: string) => `${prefix}${++counter}`;
const day = new Date(2026, 10, 28).getTime();

function line(text: string, by: string, ticked = false) {
  return {
    item_id: id("i"),
    item_text: text,
    ticked,
    added_by: by,
    added_at: day,
  };
}

type Shares = "shared_by_owner" | "may_change" | "shared_with";
type Sample = Omit<HouseholdList, Shares> & Partial<HouseholdList>;

/** A list that nobody shares, where the sample says nothing else. */
const withShares = (list: Sample): HouseholdList => ({
  shared_by_owner: false,
  may_change: true,
  shared_with: [],
  ...list,
});

/** What Sam sees of Alex's lists: one to change and one to look at. */
const forSam: Sample[] = ["Gift ideas", "Garden plan"].map((name, index) => ({
  list_id: `shared${index}`,
  list_name: name,
  list_kind: "checklist",
  owner: "alex",
  may_make_private: false,
  shared_by_owner: true,
  may_change: index === 0,
  shared_with: [{ person_id: "sam", may_change: index === 0 }],
  lines: ["Scarf", "Board game", "Plant", "Book"].map((text) =>
    line(text, "alex"),
  ),
}));

function sampleLists(): HouseholdList[] {
  if (params.get("empty")) return [];
  const samples = householdSamples();
  if (!asSam) return samples.map(withShares);
  const shared = params.get("ended") ? [] : forSam;
  return [...samples.filter((list) => !list.owner), ...shared].map(withShares);
}

function householdSamples(): Sample[] {
  return [
    {
      list_id: "shopping",
      list_name: "Shopping",
      list_kind: "checklist",
      may_make_private: false,
      lines: [
        line("Milk", "alex"),
        line("Eggs", "sam"),
        line("Olive oil", "jo"),
        line("Bread", "sam", true),
        line("Washing-up liquid", "alex", true),
        line("Butter", "jo", true),
        line("Rice", "sam", true),
        line("Tea", "alex", true),
      ],
    },
    {
      list_id: "pantry",
      list_name: "Pantry",
      list_kind: "checklist",
      may_make_private: true,
      lines: Array.from({ length: 12 }, (_, index) =>
        line(`Pantry item ${index + 1}`, "jo"),
      ),
    },
    {
      list_id: "trip",
      list_name: "Packing for the trip",
      list_kind: "checklist",
      may_make_private: true,
      lines: [
        ...["Passport", "Charger", "Sun cream", "Towels", "Tickets"].map(
          (text) => line(text, "sam", true),
        ),
        ...["Boots", "Maps"].map((text) => line(text, "sam", true)),
        line("Snacks", "jo"),
        line("Camera", "alex"),
      ],
    },
    {
      list_id: "wifi",
      list_name: "Wifi code for guests",
      list_kind: "note",
      may_make_private: true,
      lines: [
        line("Network: heem-guest", "alex"),
        line("Password: 4482-1957-6630", "alex"),
      ],
    },
    {
      list_id: "shoe",
      list_name: "Sam's shoe size",
      list_kind: "note",
      may_make_private: true,
      lines: [line("Sam's shoe size is 43", "sam")],
    },
    {
      list_id: "gifts",
      list_name: "Gift ideas",
      list_kind: "checklist",
      owner: "alex",
      may_make_private: false,
      shared_with: [
        { person_id: "sam", may_change: true },
        { person_id: "jo", may_change: false },
      ],
      lines: ["Scarf", "Board game", "Plant", "Book"].map((text) =>
        line(text, "alex"),
      ),
    },
    {
      list_id: "diary",
      list_name: "Diary",
      list_kind: "note",
      owner: "alex",
      may_make_private: false,
      lines: [line("Call the garage", "alex")],
    },
  ];
}

/** A bridge that keeps the lists in memory and applies the writes it is sent. */
function fakeBridge(): Bridge {
  let lists = sampleLists();
  const changed = new Set<(body: unknown, envelope: Envelope) => void>();
  const notify = () => {
    for (const listener of changed) listener({}, { type: "", id: 0, body: {} });
  };
  const reply = (type: string, body: unknown): Envelope => ({
    type,
    id: 1,
    body,
  });
  const edit = (listId: string, change: (list: HouseholdList) => void) => {
    const list = lists.find((entry) => entry.list_id === listId);
    if (list) change(list);
    lists = [...lists];
    notify();
  };
  const sent: { type: string; body: unknown }[] = [];
  (window as unknown as { sent: typeof sent }).sent = sent;
  return {
    send: (type: string, body: Record<string, unknown>) => {
      sent.push({ type, body });
      const listId = String(body.list_id ?? "");
      switch (type) {
        case "device_copy.list_create":
          lists = [
            ...lists,
            withShares({
              list_id: id("l"),
              list_name: String(body.list_name),
              list_kind: String(body.list_kind),
              owner: body.private ? "alex" : undefined,
              may_make_private: !body.private,
              lines: [],
            }),
          ];
          notify();
          break;
        case "device_copy.list_rename":
          edit(listId, (list) => {
            list.list_name = String(body.list_name);
          });
          break;
        case "device_copy.list_kind_change":
          edit(listId, (list) => {
            list.list_kind = String(body.list_kind);
          });
          break;
        case "device_copy.list_delete":
          lists = lists.filter((entry) => entry.list_id !== listId);
          notify();
          break;
        case "device_copy.list_item_add":
          edit(listId, (list) => {
            list.lines = [...list.lines, line(String(body.item_text), "alex")];
          });
          break;
        case "device_copy.list_item_change":
          edit(listId, (list) => {
            list.lines = list.lines.map((entry) =>
              entry.item_id === body.item_id
                ? {
                    ...entry,
                    ticked:
                      typeof body.ticked === "boolean"
                        ? body.ticked
                        : entry.ticked,
                    item_text:
                      typeof body.item_text === "string"
                        ? body.item_text
                        : entry.item_text,
                  }
                : entry,
            );
          });
          break;
        case "device_copy.list_item_remove":
          edit(listId, (list) => {
            list.lines = list.lines.filter(
              (entry) => entry.item_id !== body.item_id,
            );
          });
          break;
        case "device_copy.list_make_private":
          edit(listId, (list) => {
            list.owner = "alex";
          });
          break;
        case "device_copy.list_share":
          edit(listId, (list) => {
            list.owner = undefined;
            list.shared_with = [];
          });
          break;
      }
      return 0;
    },
    request: async (type: keyof Messages, body: unknown) => {
      if (type === "device_copy.people_read") {
        return reply("device_copy.people", { people });
      }
      if (type === "device_copy.lists_read") {
        const list_id = "shared0";
        const told = { list_id, owner: "alex", list_name: "Gift ideas" };
        const ended_shares = params.get("ended") ? [told] : [];
        return reply("device_copy.lists", { lists, ended_shares });
      }
      if (type === "lists.share" || type === "lists.end_share") {
        const share = body as Messages["lists.share"];
        const mine = { person_id: share.person_id, may_change: true };
        if (asSam) {
          lists = lists.filter((list) => list.list_id !== share.list_id);
          notify();
        } else {
          edit(share.list_id, (list) => {
            list.shared_with = list.shared_with.filter(
              (one) => one.person_id !== share.person_id,
            );
            if (type === "lists.share") {
              const { may_change } = share;
              list.shared_with = [...list.shared_with, { ...mine, may_change }];
            }
          });
        }
        return reply("enrolment.done", {});
      }
      if (type === "lists.send_targets_read") {
        return reply("lists.send_targets", {
          devices: [
            { device_id: "d2", device_name: "Kitchen tablet" },
            { device_id: "d3", device_name: "Hallway display" },
          ],
        });
      }
      if (type === "device_copy.layout_read") {
        const screen = (body as { screen: string }).screen;
        const layout = bundledLayouts[screen];
        return reply("device_copy.layout", {
          screen,
          layout_version: layout?.layout_version ?? 0,
          a2ui_layout: layout?.a2ui_layout ?? [],
        });
      }
      return reply("none", {});
    },
    subscribe: () => () => {},
    on: (
      type: string,
      listener: (body: unknown, envelope: Envelope) => void,
    ) => {
      if (type !== "device_copy.lists_changed") return () => {};
      changed.add(listener);
      return () => changed.delete(listener);
    },
    close: () => {},
  } as unknown as Bridge;
}

const bridge = answeringWrites(fakeBridge());
const person = asSam
  ? ({ name: "Sam", initial: "S", accent: "ember" } as const)
  : ({ name: "Alex", initial: "A", accent: "tide" } as const);

function Demo() {
  const widthClass = useWidthClass();
  const [barKeys, setBarKeys] = useState([
    "overview",
    "assistant",
    "timeline",
    "chat",
  ]);
  const [pinned, setPinned] = useState<string | undefined>();
  return (
    <div
      className={`${params.get("scheme") === "dark" ? "dark" : "light"} accent-tide bg-bg text-text`}
    >
      <HeemIconProvider small>
        <ReducedMotionProvider reduced>
          <AppLayout
            areas={screenAreas}
            barKeys={barKeys}
            openKey="lists"
            onOpen={() => {}}
            onBarChange={setBarKeys}
            widthClass={widthClass}
            person={person}
          >
            <ListsArea
              bridge={bridge}
              now={Date.now()}
              widthClass={widthClass}
              onPin={setPinned}
              openListId={params.get("open") ?? undefined}
              connected={!params.get("offline")}
            />
            <output id="pinned" hidden>
              {pinned}
            </output>
          </AppLayout>
        </ReducedMotionProvider>
      </HeemIconProvider>
    </div>
  );
}

const root = document.getElementById("root");
if (root) createRoot(root).render(<Demo />);
