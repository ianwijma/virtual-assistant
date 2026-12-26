// What every component of a composed card shares: how it is bound to its
// schema, and what it knows of the card around it.

import { createComponentImplementation } from "@a2ui/react";
import { type ComponentContext, DataModel } from "@a2ui/web_core";
import type { ComponentApi } from "@a2ui/web_core/v1_0";
import {
  type ComponentType,
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { FieldMessage } from "../../core/field/Field";

/** The card around a component. */
export type CardAround = {
  /** It was asked for: its timer, list or email shows large. */
  large?: boolean;
  /** The card takes no touch: it waits for the server, or was answered. */
  locked: boolean;
  /**
   * The card points at a timer or a list, so the other parts are switched off
   * one by one: those stay live in an answered card.
   */
  offByPart?: boolean;
  /** The timers and lists take no touch. */
  householdLocked?: boolean;
  /** Where in the card's data the person entered something. Inputs add to it. */
  enteredPlaces: Set<string>;
  /** The button that waits for the server. */
  waitingButton?: string;
  /** A button that sends an answer was pressed. */
  onAnswerPressed: (button: string) => void;
};

export const CardAroundContext = createContext<CardAround>({
  locked: false,
  enteredPlaces: new Set(),
  onAnswerPressed: () => {},
});

export function useCardAround(): CardAround {
  return useContext(CardAroundContext);
}

export type BuildChild = (id: string, basePath?: string) => ReactNode;

/** What a view gets: its values, already read from the card's data. */
export type ViewProps<Values> = {
  props: Values;
  context: ComponentContext;
  buildChild: BuildChild;
  /** Takes the element that carries a name the card gives the component. */
  accessibilityRef?: (element: Element | null) => void;
};

/** The cards that point at something real: a timer, a list, a notification. */
export const householdNames = new Set([
  "TimerCard",
  "AlarmCard",
  "ReminderCard",
  "Checklist",
  "Note",
  "NotificationCard",
  "ApprovalPrompt",
]);

// What holds other components: switching it off would switch them off too.
const holders = new Set([
  "Row",
  "Column",
  "List",
  "Card",
  "Tabs",
  "Modal",
  "SettingsFields",
]);

/** A part of a card that is switched off by itself. */
function Part({ children }: { children: ReactNode }) {
  const { locked, offByPart } = useCardAround();
  return offByPart ? (
    <div className="contents" inert={locked}>
      {children}
    </div>
  ) : (
    children
  );
}

/** Ties a view to the schema the server checks a card against. */
export function drawn<Values>(
  api: ComponentApi,
  View: ComponentType<ViewProps<Values>>,
) {
  return createComponentImplementation(
    api,
    ({ props, context, buildChild, accessibilityRef }) => {
      const own = (
        <View
          props={props as Values}
          context={context}
          buildChild={buildChild}
          accessibilityRef={accessibilityRef}
        />
      );
      const view =
        holders.has(api.name) || householdNames.has(api.name) ? (
          own
        ) : (
          <Part>{own}</Part>
        );
      const { weight } = props as { weight?: unknown };
      if (typeof weight !== "number") return view;
      return (
        <div className="flex min-w-[0] flex-col" style={{ flex: weight }}>
          {view}
        </div>
      );
    },
  );
}

/** A value as plain characters. Nothing in it is read as markup. */
export function plainText(value: unknown): string {
  if (typeof value === "string") return value;
  return typeof value === "number" || typeof value === "boolean"
    ? String(value)
    : "";
}

/** A property as the card wrote it, before its value was read. */
export function writtenProperty(
  context: ComponentContext,
  name: string,
): unknown {
  return context.componentModel.properties[name];
}

/** The values every input has. */
export type InputValues<Value> = {
  label?: unknown;
  value?: Value;
  setValue?: (value: Value) => void;
  isValid?: boolean;
  validationErrors?: string[];
  "@accessibility"?: unknown;
};

/**
 * What the inputs share. An input whose value is not bound to the card's data
 * has nowhere to keep what is entered, so it is off instead of losing it.
 * What a check of the card says shows once the person has left the input.
 *
 * `shown` is the value as the input shows it. What a person sees is what is
 * sent: when the card's data holds something else, the shown value is put there.
 * That ends at the first entry of the person in that place, so that another
 * input bound to it never undoes what was entered.
 */
export function useCardInput<Value>(
  { props, context, accessibilityRef }: ViewProps<InputValues<Value>>,
  control: string,
  shown: Value,
  /** The property the card binds, when it is not `value`. */
  property = "value",
) {
  const { locked, enteredPlaces } = useCardAround();
  const [left, setLeft] = useState(false);
  const written = writtenProperty(context, property);
  const place =
    typeof written === "object" && written !== null && "@path" in written
      ? DataModel.resolvePath(
          String(written["@path"]),
          context.dataContext.path,
        )
      : undefined;
  const bound = place !== undefined;
  const { setValue } = props;
  // Read from the data itself: the renderer gives a value that is not there as
  // an empty one, and a missing value must be put there too.
  const { surface } = context.dataContext;
  const value: unknown = bound ? surface?.dataModel.get(place) : undefined;
  // Two inputs may be bound to one place and show it differently. Each puts a
  // value right once, so they never keep changing it back and forth.
  const putRight = useRef(new Set<string>());
  const kept = JSON.stringify(value) ?? "";
  const visible = JSON.stringify(shown);
  useEffect(() => {
    if (locked || place === undefined || kept === visible) return;
    if (enteredPlaces.has(place) || putRight.current.has(kept)) return;
    putRight.current.add(kept);
    setValue?.(JSON.parse(visible) as Value);
  }, [locked, place, kept, visible, setValue, enteredPlaces]);
  const named = props["@accessibility"] !== undefined;
  const ref = useCallback(
    (element: HTMLElement | null) => {
      if (named) accessibilityRef?.(element?.querySelector(control) ?? null);
    },
    [named, accessibilityRef, control],
  );
  return {
    disabled: locked || !bound,
    setValue: (next: Value) => {
      if (place !== undefined) enteredPlaces.add(place);
      setValue?.(next);
    },
    message:
      left && props.isValid === false
        ? props.validationErrors?.join(" ") || undefined
        : undefined,
    /** For the element around the input. */
    frame: {
      ref,
      onBlur: () => setLeft(true),
      className: "flex w-full min-w-[0] flex-col gap-1",
    },
  };
}

/** The line under an input that says what a check of the card found. */
export function InputMessage({
  id,
  message,
}: {
  id: string;
  message?: string;
}) {
  return message ? <FieldMessage id={id}>{message}</FieldMessage> : null;
}
