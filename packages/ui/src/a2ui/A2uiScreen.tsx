import { A2uiSurface, type ReactCatalogComponent } from "@a2ui/react";
import { type Catalog, MessageProcessor } from "@a2ui/web_core";
import { basicCatalog } from "@a2ui/web_core/catalogs/basic/v1";
import { Component, type ReactNode, useEffect, useMemo, useRef } from "react";
import { heemCatalog } from "./catalog";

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
};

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
}: A2uiScreenProps) {
  const actionRef = useRef(onAction);
  actionRef.current = onAction;
  const dataRef = useRef(dataModel);
  dataRef.current = dataModel;
  const errorRef = useRef(onLayoutError);
  errorRef.current = onLayoutError;

  const built = useMemo(() => {
    try {
      const surfaceId = surfaceIdOf(layout);
      if (!surfaceId) throw new Error("the layout creates no surface");
      checkComponentsKnown(layout, [basicCatalog, heemCatalog]);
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
  }, [layout]);

  useEffect(() => {
    if (!built) errorRef.current?.();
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
    <div className="contents [&_.a2ui-text-caption]:type-caption [&_.a2ui-text-caption]:tracking-[.04em] [&_.a2ui-text-caption]:text-text-2 [&_.a2ui-text-caption]:uppercase [&_.a2ui-text-caption_em]:not-italic">
      <DrawGuard
        key={surfaceKeyOf(built.surface)}
        onError={() => errorRef.current?.()}
      >
        <A2uiSurface surface={built.surface} />
      </DrawGuard>
    </div>
  );
}
