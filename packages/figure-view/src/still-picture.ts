import init, { stillPicture } from "#heem-figure-wasm";

/**
 * The still picture of a figure with these choices, from its package. It needs
 * no WebGL. `null` when the package holds no picture. An unknown or missing
 * choice gives the picture of the first choice.
 */
export async function readStillPicture(
  packageUrl: string,
  choices: Record<string, string>,
): Promise<Blob | null> {
  await init();
  const response = await fetch(packageUrl);
  if (!response.ok) {
    throw new Error(`figure package ${packageUrl}: HTTP ${response.status}`);
  }
  const picture = stillPicture(
    new Uint8Array(await response.arrayBuffer()),
    JSON.stringify(choices),
  );
  return picture
    ? new Blob([new Uint8Array(picture)], { type: "image/webp" })
    : null;
}
