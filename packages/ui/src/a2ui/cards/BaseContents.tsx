// How a composed card lays things out: rows, columns, lists, boxes, tabs and
// modals. Pictures and sound are in `media.tsx`.

import type { ComponentContext } from "@a2ui/web_core";
import {
  Children,
  createContext,
  type KeyboardEvent,
  type ReactNode,
  useId,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Sheet, SheetLayer } from "../../composed/frames/sheet/Sheet";
import { ChoiceChip } from "../../core/chip/Chip";
import { Divider } from "../../core/label/Label";
import { cx } from "../../core/shared/hooks";
import { radioKeyTarget } from "../../core/shared/radio-group";
import { themeHost } from "../../core/shared/theme-host";
import { Surface } from "../../core/surface/Surface";
import { childIdsOf } from "../childIds";
import {
  type BuildChild,
  plainText,
  useCardAround,
  type ViewProps,
  writtenProperty,
} from "./drawing";

type ChildReference = string | { id: string; basePath?: string };

export function buildChildren(
  children: unknown,
  buildChild: BuildChild,
): ReactNode[] {
  const references = Array.isArray(children)
    ? (children as ChildReference[])
    : [];
  return references.map((reference) =>
    typeof reference === "string"
      ? buildChild(reference)
      : buildChild(reference.id, reference.basePath),
  );
}

/** The kinds of the children a component names, before they are drawn. */
function childKinds(context: ComponentContext): (string | undefined)[] {
  return childIdsOf({
    children: writtenProperty(context, "children"),
  }).map((id) => context.surfaceComponents.get(id)?.type);
}

// ------------------------------------------------------ rows, columns and lists

const justified: Record<string, string> = {
  center: "justify-center",
  end: "justify-end",
  spaceAround: "justify-around",
  spaceBetween: "justify-between",
  spaceEvenly: "justify-evenly",
};

const aligned: Record<string, string> = {
  start: "items-start",
  center: "items-center",
  end: "items-end",
  stretch: "items-stretch",
};

type LayoutValues = { children?: unknown; justify?: string; align?: string };

export function RowView({
  props,
  context,
  buildChild,
}: ViewProps<LayoutValues>) {
  const kinds = childKinds(context);
  // Buttons go on to a next line on a narrow card; all else shrinks to fit.
  const wraps = kinds.length > 0 && kinds.every((kind) => kind === "Button");
  return (
    <div
      className={cx(
        "flex w-full min-w-[0] gap-3",
        wraps && "flex-wrap",
        justified[props.justify ?? ""],
        aligned[props.align ?? "stretch"],
      )}
    >
      {buildChildren(props.children, buildChild)}
    </div>
  );
}

export function ColumnView({ props, buildChild }: ViewProps<LayoutValues>) {
  return (
    <div
      className={cx(
        "flex min-w-[0] flex-col gap-3",
        justified[props.justify ?? ""],
        aligned[props.align ?? "stretch"],
      )}
    >
      {buildChildren(props.children, buildChild)}
    </div>
  );
}

type ListValues = {
  children?: unknown;
  direction?: "vertical" | "horizontal";
  align?: string;
};

export function ListView({ props, buildChild }: ViewProps<ListValues>) {
  const sideways = props.direction === "horizontal";
  return (
    <ul
      // biome-ignore lint/a11y/noRedundantRoles: WebKit drops the role of a list drawn without its marks
      role="list"
      className={cx(
        "m-[0] flex min-w-[0] list-none gap-2 p-[0]",
        sideways ? "overflow-x-auto [scrollbar-width:thin]" : "flex-col",
        aligned[props.align ?? "stretch"],
      )}
    >
      {Children.map(buildChildren(props.children, buildChild), (child) => (
        <li className={cx("flex min-w-[0] flex-col", sideways && "flex-none")}>
          {child}
        </li>
      ))}
    </ul>
  );
}

// ------------------------------------------------------------------ box and line

/** A box in the card. As the root it is the card itself, not a box in it. */
export function CardView({
  props,
  context,
  buildChild,
}: ViewProps<{ child?: string }>) {
  const child = props.child ? buildChild(props.child) : null;
  if (context.componentModel.id === "root") return child;
  return (
    <Surface level={2} className="flex min-w-[0] flex-col p-3">
      {child}
    </Surface>
  );
}

export function DividerView({ props }: ViewProps<{ axis?: string }>) {
  return props.axis === "vertical" ? (
    <span aria-hidden="true" className="w-px flex-none self-stretch bg-line" />
  ) : (
    <Divider className="w-full" />
  );
}

// ------------------------------------------------------------------------- tabs

type TabsValues = { tabs?: { title?: unknown; child?: string }[] };

// A chip says it is pressed; a tab says it is selected instead.
const tabRole = { role: "tab", "aria-pressed": undefined };

export function TabsView({ props, buildChild }: ViewProps<TabsValues>) {
  const id = useId();
  const [opened, setOpened] = useState(0);
  const row = useRef<HTMLDivElement>(null);
  const tabs = props.tabs ?? [];
  const { locked, offByPart } = useCardAround();
  const open = opened < tabs.length ? opened : 0;
  const child = tabs[open]?.child;
  const move = (event: KeyboardEvent) => {
    const to = radioKeyTarget(
      event.key,
      tabs.map(() => false),
      open,
    );
    if (to === null) return;
    event.preventDefault();
    setOpened(to);
    row.current?.querySelectorAll<HTMLElement>('[role="tab"]')[to]?.focus();
  };
  return (
    <div className="flex min-w-[0] flex-col gap-3">
      <div
        ref={row}
        role="tablist"
        onKeyDown={move}
        inert={offByPart && locked}
        className="flex flex-wrap gap-2"
      >
        {tabs.map((tab, index) => (
          <ChoiceChip
            key={index}
            {...tabRole}
            id={`${id}-tab-${index}`}
            aria-selected={index === open}
            aria-controls={`${id}-panel`}
            tabIndex={index === open ? 0 : -1}
            chosen={index === open}
            onClick={() => setOpened(index)}
          >
            {plainText(tab.title)}
          </ChoiceChip>
        ))}
      </div>
      <div
        role="tabpanel"
        id={`${id}-panel`}
        aria-labelledby={`${id}-tab-${open}`}
        className="flex min-w-[0] flex-col"
      >
        {child ? buildChild(child) : null}
      </div>
    </div>
  );
}

// ------------------------------------------------------------------------ modal

/** Opens the modal around it: what a button in a modal's trigger does. */
export const ModalTriggerContext = createContext<(() => void) | undefined>(
  undefined,
);

/** Whether a component is a button, or has one somewhere in it. */
function leadsToButton(
  context: ComponentContext,
  id: string,
  seen = new Set<string>(),
): boolean {
  const component = context.surfaceComponents.get(id);
  if (!component || seen.has(id)) return false;
  seen.add(id);
  return (
    component.type === "Button" ||
    childIdsOf({ ...component.properties, component: component.type }).some(
      (child) => leadsToButton(context, child, seen),
    )
  );
}

type ModalValues = { trigger?: string; content?: string };

export function ModalView({
  props,
  context,
  buildChild,
}: ViewProps<ModalValues>) {
  const { locked } = useCardAround();
  const place = useRef<HTMLDivElement>(null);
  const [sheet, setSheet] = useState<{ host: HTMLElement; name: string }>();
  const [open, setOpen] = useState(false);
  const show = () => {
    const name = place.current?.textContent?.trim();
    setSheet({ host: themeHost(place.current), name: name || "More" });
    setOpen(true);
  };
  const trigger = props.trigger ? buildChild(props.trigger) : null;
  const pressable = leadsToButton(
    context,
    String(writtenProperty(context, "trigger")),
  );
  return (
    <div ref={place} className="flex min-w-[0] flex-col">
      {pressable ? (
        <ModalTriggerContext.Provider value={show}>
          {trigger}
        </ModalTriggerContext.Provider>
      ) : (
        <button
          type="button"
          aria-haspopup="dialog"
          disabled={locked}
          onClick={show}
          className="cursor-pointer rounded-sm border-0 bg-transparent p-[0] text-left text-text outline-solid outline-transparent outline-focus outline-offset-focus focus-visible:outline-accent disabled:cursor-default"
        >
          {trigger}
        </button>
      )}
      {sheet
        ? createPortal(
            <div className="pointer-events-none fixed inset-[0px] z-50">
              <SheetLayer
                // A card that waits or was answered closes what it opened.
                open={open && !locked}
                onDismiss={() => setOpen(false)}
                className="pointer-events-auto"
              >
                <Sheet
                  label={sheet.name}
                  onClose={() => setOpen(false)}
                  // What is entered here is kept by the card, open or closed.
                  unsaved={false}
                >
                  <div className="flex min-w-[0] flex-col pt-[calc(var(--control-h-sm)-var(--s-2))]">
                    {props.content ? buildChild(props.content) : null}
                  </div>
                </Sheet>
              </SheetLayer>
            </div>,
            sheet.host,
          )
        : null}
    </div>
  );
}
