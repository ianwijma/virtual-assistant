/**
 * Stops an iPhone or iPad from zooming in on a field that is touched. It does
 * so for every field with text under 16 pixels, up to the largest scale the
 * page allows. Zooming with two fingers in Safari does not listen to that
 * scale, but in other browsers it does, so only iOS gets it.
 */
export function stopFieldZoom() {
  // Only the browsers of iOS know this property.
  if (!CSS.supports("-webkit-touch-callout", "none")) return;
  const viewport = document.querySelector<HTMLMetaElement>(
    'meta[name="viewport"]',
  );
  if (viewport) viewport.content += ", maximum-scale=1";
}
