// The page make.mjs opens: it draws the still picture of one choice with the
// renderer of the live figure, so the light and the framing are the same.

import init, { DriveHandle } from "../../../packages/figure-view/wasm/heem_figure.js";
import { FigureView } from "../../../packages/figure-view/src/figure-view.ts";

/** The picture's width and height in pixels. */
const SIZE = 640;
/** How far the figure is turned to its left, in radians. */
const TURN = 0.27;
/** An open-eyed smile over the idle face, as the friendly look of the design. */
const SMILE = 0.85;
/** The idle clip runs this long first, so the springs have come to rest. */
const SETTLE_SECONDS = 2;
const STEP_SECONDS = 1 / 30;
const QUALITY = 0.86;

const packages = new Map();

async function packageBytes(url) {
  if (!packages.has(url)) {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
    packages.set(url, new Uint8Array(await response.arrayBuffer()));
  }
  return packages.get(url);
}

/** The still picture as a webp data URL. */
window.drawStill = async (packageUrl, figureId, options) => {
  await init();
  const canvas = document.createElement("canvas");
  document.body.replaceChildren(canvas);
  const reference = { id: figureId, version: "", hash: "", options };
  // The seed is fixed: the same package gives the same picture.
  const handle = DriveHandle.forCharacter(
    await packageBytes(packageUrl),
    JSON.stringify(reference),
    1,
  );
  const view = new FigureView(canvas);
  await view.load(handle.modelBytes());
  await view.setLook(
    handle.hiddenParts(),
    new Map(
      handle
        .texturedMaterials()
        .map((material) => [material, handle.textureBytes(material)]),
    ),
  );
  view.vrm.scene.rotation.y = TURN;
  for (let time = 0; time < SETTLE_SECONDS; time += STEP_SECONDS) {
    const pose = JSON.parse(handle.step(STEP_SECONDS, -1));
    pose.expressions = [
      ...pose.expressions.filter(
        // The eyes stay open and look ahead.
        ({ name }) => !/^(blink|look)/.test(name) && name !== "smile",
      ),
      { name: "smile", weight: SMILE },
    ];
    view.applyPose(pose);
    view.update(STEP_SECONDS);
  }
  // Drawn at twice the size and made smaller, for smooth edges. Read in the
  // same task as the last frame: the canvas is empty after it.
  const picture = document.createElement("canvas");
  picture.width = SIZE;
  picture.height = SIZE;
  const context = picture.getContext("2d");
  context.imageSmoothingQuality = "high";
  context.drawImage(canvas, 0, 0, SIZE, SIZE);
  view.dispose();
  handle.free();
  return picture.toDataURL("image/webp", QUALITY);
};

/** All pictures with their names, on a light and on a dark ground, as a PNG data URL. */
window.drawSheet = async (pictures) => {
  const tile = 220;
  const columns = 10;
  const rows = [];
  for (const picture of pictures) {
    const last = rows.at(-1);
    if (last?.[0].figure === picture.figure && last.length < columns)
      last.push(picture);
    else rows.push([picture]);
  }
  const rowHeight = tile + 24;
  const sheet = document.createElement("canvas");
  sheet.width = tile * columns;
  sheet.height = rowHeight * rows.length * 2;
  const context = sheet.getContext("2d");
  context.font = "15px sans-serif";
  context.textAlign = "center";
  context.imageSmoothingQuality = "high";
  let y = 0;
  for (const [ground, ink] of [
    ["#f6f4f0", "#222222"],
    ["#17191f", "#eeeeee"],
  ]) {
    context.fillStyle = ground;
    context.fillRect(0, y, sheet.width, rowHeight * rows.length);
    for (const row of rows) {
      for (const [column, { figure, choice, url }] of row.entries()) {
        const image = new Image();
        image.src = url;
        await image.decode();
        context.drawImage(image, column * tile, y, tile, tile);
        context.strokeStyle = "#8886";
        context.strokeRect(column * tile, y, tile, tile);
        context.fillStyle = ink;
        context.fillText(
          `${figure}: ${choice}`,
          (column + 0.5) * tile,
          y + tile + 16,
        );
      }
      y += rowHeight;
    }
  }
  return sheet.toDataURL("image/png");
};
window.ready = true;
