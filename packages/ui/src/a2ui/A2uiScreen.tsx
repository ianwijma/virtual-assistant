import { A2uiSurface, type ReactCatalogComponent } from "@a2ui/react";
import { type Catalog, MessageProcessor } from "@a2ui/web_core";
import { basicCatalog } from "@a2ui/web_core/catalogs/basic/v1";
import { useEffect, useMemo, useRef } from "react";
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
};

/** The id of the surface the layout creates. */
function surfaceIdOf(layout: readonly A2uiMessage[]): string | undefined {
  for (const message of layout) {
    const created = message.createSurface as { surfaceId?: string } | undefined;
    if (created?.surfaceId) return created.surfaceId;
  }
  return undefined;
}

function dataMessage(surfaceId: string, value: Record<string, unknown>) {
  return {
    version: "1.0",
    updateDataModel: { surfaceId, path: "/", value },
  };
}

/**
 * Draws a layout from the server or the bundled one. A new layout makes a
 * fresh surface; new data only updates the data model.
 */
export function A2uiScreen({ layout, dataModel, onAction }: A2uiScreenProps) {
  const actionRef = useRef(onAction);
  actionRef.current = onAction;
  const dataRef = useRef(dataModel);
  dataRef.current = dataModel;

  const built = useMemo(() => {
    const surfaceId = surfaceIdOf(layout);
    if (!surfaceId) return undefined;
    // The basic catalog is made of web components, which the React renderer also draws.
    const processor = new MessageProcessor<ReactCatalogComponent>(
      [
        basicCatalog,
        heemCatalog,
      ] as unknown as Catalog<ReactCatalogComponent>[],
      (action) => actionRef.current?.(action.name, action.context),
    );
    try {
      processor.processMessages([
        ...layout,
        dataMessage(surfaceId, dataRef.current),
      ] as never);
    } catch (error) {
      console.warn("A2UI layout was not accepted", error);
      return undefined;
    }
    return { processor, surface: processor.model.getSurface(surfaceId) };
  }, [layout]);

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
      <A2uiSurface surface={built.surface} />
    </div>
  );
}
