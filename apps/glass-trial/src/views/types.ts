export interface ViewProps {
  /** The widened talk layout with the figure slot. */
  talk: boolean;
  /** Window transparent, no own backdrop. */
  seeThrough: boolean;
  /** The dark scheme (the figure's light follows it). */
  dark: boolean;
  /** The test: the draggable panel or menu moves by itself. */
  move: boolean;
}
