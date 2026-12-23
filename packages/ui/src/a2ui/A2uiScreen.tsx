import { A2uiSurface, type ReactCatalogComponent } from "@a2ui/react";
import {
  type Catalog,
  MessageProcessor,
  type SurfaceModel,
} from "@a2ui/web_core";
import { basicCatalog } from "@a2ui/web_core/catalogs/basic/v1";
import { Component, type ReactNode, useEffect, useMemo, useRef } from "react";
import { z } from "zod";
import { heemCatalog, heemContentAttribute } from "./catalog";
import { childIdsOf } from "./childIds";

/** One A2UI 1.0 message (createSurface, updateComponents, ...). */
export type A2uiMessage = Record<string, unknown>;

export type A2uiScreenProps = {
  /** The layout: an array of A2UI 1.0 messages that uses our catalog. */
  layout: readonly A2uiMessage[];
  /**
   * Put at the root of the data model, and put again when it changes. Left
   * out, the layout keeps the data it brings itself.
   */
  dataModel?: Record<string, unknown>;
  /**
   * The catalogs the layout may use. Left out: A2UI's basic one and ours. Keep
   * the same list between draws: a new one makes a fresh surface.
   */
  catalogs?: readonly Catalog<ReactCatalogComponent>[];
  /**
   * A touch on something that has an action. `surfaceData` is a copy of the
   * surface's data as it is at that moment.
   */
  onAction?: (
    name: string,
    context: Record<string, unknown>,
    surfaceData: Record<string, unknown>,
  ) => void;
  /** The surface's data changed, such as by typing. Gets a copy of it. */
  onDataModelChange?: (surfaceData: Record<string, unknown>) => void;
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

/** The definitions of one surface: its catalog and its components by id. */
type SurfaceDefinitions = {
  catalogId: string | undefined;
  components: Map<string, Record<string, unknown>>;
};

/**
 * The one table every static check reads: per surface, the components of its
 * createSurface and of every updateComponents, across all messages. A later
 * definition replaces an earlier one with the same id. Throws when an update
 * has no component list or names a surface that was never created.
 */
function buildSurfaceTable(
  layout: readonly A2uiMessage[],
): Map<string, SurfaceDefinitions> {
  const table = new Map<string, SurfaceDefinitions>();
  for (const message of layout) {
    const created = message.createSurface as
      | { surfaceId?: string; catalogId?: string }
      | undefined;
    if (created?.surfaceId && !table.has(created.surfaceId)) {
      table.set(created.surfaceId, {
        catalogId: created.catalogId,
        components: new Map(),
      });
    }
  }
  const define = (surface: SurfaceDefinitions, components: unknown) => {
    if (!Array.isArray(components)) {
      throw new Error("the layout has no list of components");
    }
    for (const component of components as Record<string, unknown>[]) {
      if (typeof component.id === "string") {
        surface.components.set(component.id, component);
      }
    }
  };
  for (const message of layout) {
    const created = message.createSurface as
      | { surfaceId?: string; components?: unknown }
      | undefined;
    if (created?.surfaceId && created.components !== undefined) {
      define(
        table.get(created.surfaceId) as SurfaceDefinitions,
        created.components,
      );
    }
    const update = message.updateComponents as
      | { surfaceId?: string; components?: unknown }
      | undefined;
    if (!update) continue;
    const surface = update.surfaceId ? table.get(update.surfaceId) : undefined;
    if (!surface) throw new Error("update for a surface never created");
    define(surface, update.components);
  }
  return table;
}

/** Throws when the surface that is drawn has no component with the id root. */
function checkRootDefined(
  table: ReadonlyMap<string, SurfaceDefinitions>,
  surfaceId: string,
) {
  if (!table.get(surfaceId)?.components.has("root")) {
    throw new Error("the layout has no root component");
  }
}

/**
 * Throws when a component is unknown to the catalogs the renderer has: the
 * renderer draws such a component as nothing, without an error. A component
 * names its own catalog with @catalogId, else its surface's catalog is used.
 */
function checkComponentsKnown(
  table: ReadonlyMap<string, SurfaceDefinitions>,
  catalogs: readonly { id: string; components: ReadonlyMap<string, unknown> }[],
) {
  for (const surface of table.values()) {
    for (const component of surface.components.values()) {
      const named = component["@catalogId"] ?? surface.catalogId;
      const catalog = catalogs.find((entry) => entry.id === named);
      if (!catalog) throw new Error(`unknown catalog ${String(named)}`);
      if (
        typeof component.component !== "string" ||
        !catalog.components.has(component.component)
      ) {
        throw new Error(`unknown component ${String(component.component)}`);
      }
    }
  }
}

/** Throws when a component names a child that the same surface does not define. */
function checkChildrenDefined(table: ReadonlyMap<string, SurfaceDefinitions>) {
  for (const { components } of table.values()) {
    for (const [id, component] of components) {
      for (const child of childIdsOf(component)) {
        if (!components.has(child)) {
          throw new Error(`component ${id} has an undefined child ${child}`);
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

/** A copy of all the data of a surface. */
function dataOf(surface: SurfaceModel): Record<string, unknown> {
  const data: unknown = surface.dataModel.get("/");
  return data && typeof data === "object" && !Array.isArray(data)
    ? structuredClone(data as Record<string, unknown>)
    : {};
}

// The basic catalog is made of web components, which the React renderer also
// draws.
const defaultCatalogs = [
  basicCatalog,
  heemCatalog,
] as unknown as readonly Catalog<ReactCatalogComponent>[];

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
  catalogs = defaultCatalogs,
  onAction,
  onDataModelChange,
  onLayoutError,
  skipStaticCheck,
}: A2uiScreenProps) {
  const actionRef = useRef(onAction);
  actionRef.current = onAction;
  const dataChangeRef = useRef(onDataModelChange);
  dataChangeRef.current = onDataModelChange;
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
        const table = buildSurfaceTable(layout);
        checkRootDefined(table, surfaceId);
        checkComponentsKnown(table, catalogs);
        checkChildrenDefined(table);
      }
      const processor: MessageProcessor<ReactCatalogComponent> =
        new MessageProcessor<ReactCatalogComponent>(
          [...catalogs],
          // A view may add values it knows (the touched line) as extensions.
          (action) => {
            const touched = processor.model.getSurface(action.surfaceId);
            if (!touched) return;
            actionRef.current?.(
              action.name,
              { ...action.context, ...action.metadata?.extensions },
              dataOf(touched),
            );
          },
        );
      processor.processMessages([
        ...layout,
        ...(dataRef.current ? [dataMessage(surfaceId, dataRef.current)] : []),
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
  }, [layout, catalogs, skipStaticCheck]);

  useEffect(() => {
    if (!built) errorRef.current?.();
  }, [built]);

  const listensToData = onDataModelChange !== undefined;
  useEffect(() => {
    if (!built || !listensToData) return;
    const { surface } = built;
    const listening = surface.dataModel.subscribe("/", () =>
      dataChangeRef.current?.(dataOf(surface)),
    );
    return () => listening.unsubscribe();
  }, [built, listensToData]);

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
    if (surfaceId && dataModel) {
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
