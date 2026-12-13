import { A2uiSurface, type ReactCatalogComponent } from "@a2ui/react";
import { type Catalog, MessageProcessor } from "@a2ui/web_core";
import { basicCatalog } from "@a2ui/web_core/catalogs/basic/v1";
import { Component, type ReactNode, useEffect, useMemo, useRef } from "react";
import { z } from "zod";
import { heemCatalog, heemContentAttribute } from "./catalog";

/** One A2UI 1.0 message (createSurface, updateComponents, ...). */
export type A2uiMessage = Record<string, unknown>;

export type A2uiScreenProps = {
  /** The layout: an array of A2UI 1.0 messages that uses our catalog. */
  layout: readonly A2uiMessage[];
  /** Put at the root of the data model, and put again when it changes. */
  dataModel: Record<string, unknown>;
  /** A touch on something that has an action. */
  onAction?: (name: string, context: Record<string, unknown>) => void;
  /** The layout could not be processed or drawn. */
  onLayoutError?: () => void;
  /** For tests only: skip the static check, so the outcome check is reached. */
  skipStaticCheck?: boolean;
};

/** How long a surface may take to draw its first element before it counts as empty. */
const SURFACE_SETTLE_MS = 100;

const messageBody = z.record(z.unknown());
/** An A2UI 1.0 message: the version and exactly one known kind, nothing else. */
const messageSchema = z.union([
  z.object({ version: z.literal("1.0"), createSurface: messageBody }).strict(),
  z
    .object({ version: z.literal("1.0"), updateComponents: messageBody })
    .strict(),
  z
    .object({ version: z.literal("1.0"), updateDataModel: messageBody })
    .strict(),
  z.object({ version: z.literal("1.0"), deleteSurface: messageBody }).strict(),
]);

function checkShape(layout: readonly A2uiMessage[]) {
  if (!Array.isArray(layout)) throw new Error("the layout is not a list");
  for (const message of layout) {
    if (!messageSchema.safeParse(message).success) {
      throw new Error("a message of the layout has a wrong shape");
    }
  }
}

/** The id of the surface the layout creates. */
function surfaceIdOf(layout: readonly A2uiMessage[]): string | undefined {
  if (!Array.isArray(layout)) return undefined;
  for (const message of layout) {
    const created = (message as A2uiMessage | null)?.createSurface as
      | { surfaceId?: string }
      | undefined;
    if (created?.surfaceId) return created.surfaceId;
  }
  return undefined;
}

/**
 * Throws when a component is unknown to the catalogs the renderer has: the
 * renderer draws such a component as nothing, without an error.
 */
function checkComponentsKnown(
  layout: readonly A2uiMessage[],
  catalogs: readonly { id: string; components: ReadonlyMap<string, unknown> }[],
) {
  // Each surface resolves its components with its own catalog.
  const catalogIds = new Map<string, string | undefined>();
  for (const message of layout) {
    const created = message.createSurface as
      | { surfaceId?: string; catalogId?: string }
      | undefined;
    if (created?.surfaceId && !catalogIds.has(created.surfaceId)) {
      catalogIds.set(created.surfaceId, created.catalogId);
    }
  }
  const checkList = (
    surfaceId: string,
    components: unknown,
    allowMissing: boolean,
  ) => {
    if (components === undefined && allowMissing) return;
    if (!Array.isArray(components)) {
      throw new Error("the layout has no list of components");
    }
    for (const component of components as Record<string, unknown>[]) {
      const named = component["@catalogId"] ?? catalogIds.get(surfaceId);
      const catalog = catalogs.find((entry) => entry.id === named);
      if (!catalog) throw new Error(`unknown catalog ${String(named)}`);
      if (
        typeof component.component !== "string" ||
        !catalog.components.has(component.component)
      ) {
        throw new Error(`unknown component ${String(component.component)}`);
      }
    }
  };
  for (const message of layout) {
    const created = message.createSurface as
      | { surfaceId?: string; components?: unknown }
      | undefined;
    if (created?.surfaceId) {
      checkList(created.surfaceId, created.components, true);
    }
    const update = message.updateComponents as
      | { surfaceId?: string; components?: unknown }
      | undefined;
    if (!update) continue;
    if (!update.surfaceId || !catalogIds.has(update.surfaceId)) {
      throw new Error(`update for a surface never created`);
    }
    checkList(update.surfaceId, update.components, false);
  }
}

/** The ids a component refers to as children: a list, a template, or single ids. */
function childIdsOf(component: Record<string, unknown>): string[] {
  const ids: string[] = [];
  const addId = (value: unknown) => {
    if (typeof value === "string") ids.push(value);
  };
  const { children } = component;
  if (Array.isArray(children)) children.forEach(addId);
  else if (children && typeof children === "object") {
    addId((children as { componentId?: unknown }).componentId);
  }
  // The single child ids of the basic catalog: Card and Button `child`,
  // Modal `trigger` and `content`, and Tabs `tabs[].child`.
  addId(component.child);
  if (component.component === "Modal") {
    addId(component.trigger);
    addId(component.content);
  }
  if (component.component === "Tabs" && Array.isArray(component.tabs)) {
    for (const tab of component.tabs as { child?: unknown }[]) {
      addId(tab?.child);
    }
  }
  return ids;
}

/** Throws when a component names a child that the same surface does not define. */
function checkChildrenDefined(layout: readonly A2uiMessage[]) {
  const defined = new Map<string, Record<string, unknown>[]>();
  for (const message of layout) {
    for (const body of [message.createSurface, message.updateComponents] as (
      | { surfaceId?: string; components?: unknown }
      | undefined
    )[]) {
      if (!body?.surfaceId || !Array.isArray(body.components)) continue;
      const list = defined.get(body.surfaceId) ?? [];
      list.push(...(body.components as Record<string, unknown>[]));
      defined.set(body.surfaceId, list);
    }
  }
  for (const components of defined.values()) {
    const ids = new Set(components.map((component) => component.id));
    for (const component of components) {
      for (const child of childIdsOf(component)) {
        if (!ids.has(child)) {
          throw new Error(
            `component ${String(component.id)} has an undefined child ${child}`,
          );
        }
      }
    }
  }
}

const contentSelector = `img, svg, button, input, [${heemContentAttribute}]`;

/** Whether the tree, shadow roots included, holds text or a content element. */
function hasContent(root: ParentNode): boolean {
  if (root.querySelector(contentSelector)) return true;
  const text = (root as Element).textContent;
  if (text?.trim()) return true;
  for (const element of root.querySelectorAll("*")) {
    const shadow = element.shadowRoot;
    if (shadow && hasContent(shadow)) return true;
  }
  return false;
}

function dataMessage(surfaceId: string, value: Record<string, unknown>) {
  return {
    version: "1.0",
    updateDataModel: { surfaceId, path: "/", value },
  };
}

const surfaceKeys = new WeakMap<object, number>();
let nextSurfaceKey = 0;
/** A key that changes with the surface, so the guard starts fresh for a new layout. */
function surfaceKeyOf(surface: object): number {
  let key = surfaceKeys.get(surface);
  if (key === undefined) {
    key = nextSurfaceKey++;
    surfaceKeys.set(surface, key);
  }
  return key;
}

/** Draws nothing, and says so, when the surface throws while drawing. */
class DrawGuard extends Component<
  { children: ReactNode; onError: () => void },
  { failed: boolean }
> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch(error: unknown) {
    console.warn("A2UI layout could not be drawn", error);
    this.props.onError();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

/**
 * Draws a layout from the server or the bundled one. A new layout makes a
 * fresh surface; new data only updates the data model.
 */
export function A2uiScreen({
  layout,
  dataModel,
  onAction,
  onLayoutError,
  skipStaticCheck,
}: A2uiScreenProps) {
  const actionRef = useRef(onAction);
  actionRef.current = onAction;
  const dataRef = useRef(dataModel);
  dataRef.current = dataModel;
  const errorRef = useRef(onLayoutError);
  errorRef.current = onLayoutError;

  const built = useMemo(() => {
    try {
      if (!skipStaticCheck) checkShape(layout);
      const surfaceId = surfaceIdOf(layout);
      if (!surfaceId) throw new Error("the layout creates no surface");
      if (!skipStaticCheck) {
        checkComponentsKnown(layout, [basicCatalog, heemCatalog]);
        checkChildrenDefined(layout);
      }
      // The basic catalog is made of web components, which the React renderer also draws.
      const processor = new MessageProcessor<ReactCatalogComponent>(
        [
          basicCatalog,
          heemCatalog,
        ] as unknown as Catalog<ReactCatalogComponent>[],
        (action) => actionRef.current?.(action.name, action.context),
      );
      processor.processMessages([
        ...layout,
        dataMessage(surfaceId, dataRef.current),
      ] as never);
      const surface = processor.model.getSurface(surfaceId);
      if (!surface) throw new Error("the layout made no surface");
      // A layout with no root component draws nothing: that is a failure too.
      if (!surface.componentsModel.has(surface.rootId)) {
        throw new Error("the layout has no root component");
      }
      return { processor, surface };
    } catch (error) {
      console.warn("A2UI layout was not accepted", error);
      return undefined;
    }
  }, [layout, skipStaticCheck]);

  useEffect(() => {
    if (!built) errorRef.current?.();
  }, [built]);

  // The outcome check: a surface that drew no text and no content element failed.
  const container = useRef<HTMLDivElement>(null);
  // The surface fills in a little after it subscribes: look after that.
  useEffect(() => {
    if (!built) return;
    const timer = setTimeout(() => {
      if (container.current && !hasContent(container.current)) {
        console.warn("A2UI layout drew nothing");
        errorRef.current?.();
      }
    }, SURFACE_SETTLE_MS);
    return () => clearTimeout(timer);
  }, [built]);

  const applied = useRef(dataModel);
  useEffect(() => {
    if (!built || applied.current === dataModel) return;
    applied.current = dataModel;
    const surfaceId = surfaceIdOf(layout);
    if (surfaceId) {
      built.processor.processMessages([
        dataMessage(surfaceId, dataModel),
      ] as never);
    }
  }, [built, dataModel, layout]);

  if (!built?.surface) return null;
  // The basic catalog draws a caption in italics. Ours is a small label in
  // capitals, as the design's section labels are.
  return (
    <div
      ref={container}
      className="contents [&_.a2ui-text-caption]:type-caption [&_.a2ui-text-caption]:tracking-[.04em] [&_.a2ui-text-caption]:text-text-2 [&_.a2ui-text-caption]:uppercase [&_.a2ui-text-caption_em]:not-italic"
    >
      <DrawGuard
        key={surfaceKeyOf(built.surface)}
        onError={() => errorRef.current?.()}
      >
        <A2uiSurface surface={built.surface} />
      </DrawGuard>
    </div>
  );
}
