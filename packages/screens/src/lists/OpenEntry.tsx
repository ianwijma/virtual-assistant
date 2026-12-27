import { DotsThree, ListChecks, PencilSimple } from "@heem/assets/icons";
import type { Bridge, HouseholdList } from "@heem/bridge";
import {
  Avatar,
  Button,
  Icon,
  IconBox,
  MenuButton,
  type MenuTriggerProps,
  Surface,
  TopBar,
  WaitingCount,
  WaitingToSendMark,
} from "@heem/ui";
import type { ReactNode, Ref } from "react";
import { BundledLayoutScreen, type PersonData } from "../../layouts";
import { NarrowPage } from "../layout/NarrowPage";
import { useQuiet } from "../quiet/QuietProvider";
import { nameOf } from "./ShareSheet";

export type OpenEntryProps = {
  bridge: Bridge;
  list: HouseholdList;
  /** The data model of the `list` layout for this list. */
  dataModel: Record<string, unknown>;
  onAction: (name: string, context: Record<string, unknown>) => void;
  /** The items of the entry's menu. */
  menu: ReactNode;
  /** The owner, of a list that somebody else shares: named above the items. */
  sharedBy?: PersonData;
  /** A wide screen: the entry sits beside the list column with a head of its own. */
  wide?: boolean;
  /** Narrow: the back link "Lists". */
  onBack?: () => void;
  /** The `relative` element around the described screen, for the menus under its lines. */
  contentRef?: Ref<HTMLDivElement>;
};

/** What is left of a checklist, such as "3 left of 8". */
export function leftWords(list: HouseholdList): string {
  const left = list.lines.filter((line) => !line.ticked).length;
  return `${left} left of ${list.lines.length}`;
}

function MenuDots({ menu }: { menu: ReactNode }) {
  return (
    <MenuButton
      align="end"
      label="List menu"
      trigger={(props: MenuTriggerProps) => (
        <Button
          kind="quiet"
          size="small"
          iconOnly
          aria-label="List menu"
          {...props}
        >
          <Icon icon={DotsThree} />
        </Button>
      )}
    >
      {menu}
    </MenuButton>
  );
}

/**
 * One open list or note. On a phone it is a page of its own with the bar
 * "Lists, title, menu". On a wide screen it sits beside the list column, with
 * its title, what is left and the menu at the end of the title line.
 */
export function OpenEntry({
  bridge,
  list,
  dataModel,
  onAction,
  menu,
  sharedBy,
  wide,
  onBack,
  contentRef,
}: OpenEntryProps) {
  const { waitingCount, isWaiting } = useQuiet();
  // A checklist marks its own items; a note has the mark under its title bar.
  const key = `list:${list.list_id}`;
  const noteMark =
    list.list_kind === "note" &&
    isWaiting(
      (recordKey) => recordKey === key || recordKey.startsWith(`${key}/`),
    ) ? (
      <WaitingToSendMark className="type-label pb-2 text-text-2" />
    ) : null;
  const sharedLine = list.shared_by_owner ? (
    <p className="type-label m-[0] flex items-center gap-2 px-2 pb-2 text-text-2">
      {sharedBy ? (
        <Avatar
          size={24}
          name={sharedBy.name}
          photo={sharedBy.photo}
          className={sharedBy.accentClass}
        >
          {sharedBy.name.trim().charAt(0).toUpperCase()}
        </Avatar>
      ) : null}
      Shared by {nameOf(sharedBy)}
      {list.may_change ? null : " · You can look"}
    </p>
  ) : null;
  const screen = (
    <div ref={contentRef} className="relative">
      <BundledLayoutScreen
        screen="list"
        bridge={bridge}
        listId={list.list_id}
        dataModel={dataModel}
        onAction={onAction}
      />
    </div>
  );
  if (!wide) {
    return (
      <NarrowPage
        bar={
          <TopBar
            title={list.list_name}
            backLabel="Lists"
            onBack={onBack}
            action={<MenuDots menu={menu} />}
            waitingCount={waitingCount}
          />
        }
      >
        {noteMark}
        {/* The count takes the end of the bar: the menu moves into the page. */}
        {waitingCount ? (
          <div className="flex justify-end pb-2">
            <MenuDots menu={menu} />
          </div>
        ) : null}
        {sharedLine}
        {screen}
      </NarrowPage>
    );
  }
  return (
    <Surface className="flex h-full min-w-[0] flex-1 flex-col gap-4 overflow-y-auto p-5">
      <header className="flex items-start gap-4">
        <IconBox large>
          <Icon icon={list.list_kind === "note" ? PencilSimple : ListChecks} />
        </IconBox>
        <div className="flex min-w-[0] flex-1 flex-col">
          <h1 className="m-[0] type-display text-text [overflow-wrap:anywhere]">
            {list.list_name}
          </h1>
          {list.list_kind === "note" ? null : (
            <p className="m-[0] type-body text-text-2">{leftWords(list)}</p>
          )}
        </div>
        {waitingCount ? (
          <WaitingCount count={waitingCount} form="wide" />
        ) : null}
        <MenuDots menu={menu} />
      </header>
      {noteMark}
      {sharedLine}
      {screen}
    </Surface>
  );
}
