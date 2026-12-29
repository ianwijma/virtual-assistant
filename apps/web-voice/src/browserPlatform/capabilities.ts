import type { Capabilities } from "@heem/bridge";

/** Whether this browser has WebGL 2, which the moving figure is drawn with. */
function canDrawFigure() {
  const context = document.createElement("canvas").getContext("webgl2");
  if (!context) return false;
  // A browser gives a page only a few at a time.
  context.getExtension("WEBGL_lose_context")?.loseContext();
  return true;
}

/**
 * What the web app can do. The core says the same each time it connects, and
 * the sound of a call adds to it. Without WebGL 2 no figure shows at all, so
 * `character` is left out then.
 */
export const capabilities: Capabilities = {
  screen: true,
  text_input: true,
  web_app: true,
  ...(canDrawFigure() && { character: "live" }),
};
