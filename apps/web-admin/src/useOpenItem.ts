import { type Dispatch, type SetStateAction, useState } from "react";

/** What a page is told of the item that is open on it. */
export type OpenItemProps = {
  /** The id of the open item, from the address. */
  item?: string;
  /** Opens another item, or none. The frame puts it in the address. */
  onItemChange?: Dispatch<SetStateAction<string | undefined>>;
};

/**
 * The item that is open on a page, and a way to open another one. In a frame
 * it is the frame's, so that it has an address. Without one it is the page's,
 * which begins with `start`.
 */
export function useOpenItem(
  { item, onItemChange }: OpenItemProps,
  start?: () => string | undefined,
) {
  const [own, setOwn] = useState(start);
  return onItemChange
    ? ([item, onItemChange] as const)
    : ([own, setOwn] as const);
}
