// What the Lists screen and a list's card send to the core's copy.

import type { Bridge, HouseholdList } from "@heem/bridge";
import { useCallback, useMemo } from "react";
import { requestSave } from "../saving/useFormSave";
import { type NoteEdit, saveAsNew, saveNote } from "./saveNote";

export function useListActions(bridge: Bridge) {
  const write = useCallback(
    (type: Parameters<Bridge["send"]>[0], body: unknown) => {
      bridge.send(type, body as never);
    },
    [bridge],
  );

  return useMemo(() => {
    const addItem = (listId: string, text: string) =>
      write("device_copy.list_item_add", {
        list_id: listId,
        item_text: text,
      });
    const editItem = (listId: string, itemId: string, text: string) =>
      write("device_copy.list_item_change", {
        list_id: listId,
        item_id: itemId,
        item_text: text,
      });
    const removeItem = (listId: string, itemId: string) =>
      write("device_copy.list_item_remove", {
        list_id: listId,
        item_id: itemId,
      });
    // What a form sheet saves: true once the core says so.
    const createList = (listName: string, listKind: string, own: boolean) =>
      requestSave(bridge, "device_copy.list_create", {
        list_name: listName,
        list_kind: listKind,
        private: own,
      });
    const rename = (listId: string, name: string) =>
      requestSave(bridge, "device_copy.list_rename", {
        list_id: listId,
        list_name: name,
      });
    const changeKind = (listId: string, kind: string) =>
      write("device_copy.list_kind_change", {
        list_id: listId,
        list_kind: kind,
      });
    return {
      write,
      addItem,
      editItem,
      removeItem,
      createList,
      rename,
      changeKind,
      /** Ticks an open line, and unticks a ticked one. */
      toggleItem: (list: HouseholdList | undefined, itemId: string) => {
        const line = list?.lines.find((entry) => entry.item_id === itemId);
        if (list && line) {
          write("device_copy.list_item_change", {
            list_id: list.list_id,
            item_id: itemId,
            ticked: !line.ticked,
          });
        }
      },
      /** New words for a line. One that was removed meanwhile comes back with them. */
      saveItemText: (list: HouseholdList, itemId: string, text: string) => {
        const { list_id } = list;
        return list.lines.some((line) => line.item_id === itemId)
          ? requestSave(bridge, "device_copy.list_item_change", {
              list_id,
              item_id: itemId,
              item_text: text,
            })
          : requestSave(bridge, "device_copy.list_item_add", {
              list_id,
              item_text: text,
            });
      },
      /** The same form, of a note that was deleted: see `saveAsNew`. */
      saveAsNew: (gone: HouseholdList, edit: NoteEdit) =>
        saveAsNew(bridge, gone, edit),
      /** A note's edit form was saved: see `saveNote`. */
      saveNote: (
        before: HouseholdList,
        edit: NoteEdit,
        now: HouseholdList["lines"],
      ) => saveNote(bridge, before, edit, now),
    };
  }, [bridge, write]);
}
