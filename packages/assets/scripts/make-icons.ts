// Makes every icon of Heem from the one drawing below: the logo files, the
// desktop's PNGs, Android's adaptive icon and the favicons of the admin panel
// and the web app.
// Run `just icons` after a change of the drawing, and commit what it writes.
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repository = fileURLToPath(new URL("../../..", import.meta.url));
const client = join(repository, "apps/client");
const made = "Made by packages/assets/scripts/make-icons.ts.";

// The butterfly on a canvas of 24, the drawing of the tray icon. Each path of
// a side is the left one; the right one is its mirror image.
const wings = [
  "M10 14C3.5 14.5 0.5 8 1.6 2.4C1.8 1.4 2.8 1.1 3.6 1.6C8.5 4.2 10.8 8.5 11 13Z",
  "M10 17C5.5 15.8 1.8 17.8 2.8 21C3.6 23.2 8.6 23 10.6 19Z",
];
const feeler = "M10.6 9.4Q10.4 7 9.2 5.8";
const feelerWidth = 1.2;
const feelerTip = ellipse(9, 5.6, 1.1, 1.1);

type Form = {
  head: number;
  /** Where the wings stop, so that the head stands free of them. */
  gap: number;
  eye: [across: number, down: number];
  /** How far each eye is from the middle. */
  eyeFromMiddle: number;
  feelers: boolean;
};
const regular: Form = {
  head: 4.3,
  gap: 5.6,
  eye: [0.95, 1.3],
  eyeFromMiddle: 1.4,
  feelers: true,
};
/**
 * For 32 pixels and less, where the eyes would run together and the feelers
 * into the wings.
 */
const small: Form = {
  head: 5,
  gap: 6.3,
  eye: [1, 1.6],
  eyeFromMiddle: 2,
  feelers: false,
};

/** An ellipse as a path, drawn against the clock. */
function ellipse(x: number, y: number, rx: number, ry: number): string {
  return `M${x - rx} ${y}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0Z`;
}

/** The whole canvas with the clock, less the gap against it: a hole. */
const aroundHead = (form: Form) =>
  `M0 0H24V24H0Z${ellipse(12, 14, form.gap, form.gap)}`;
/** The head with the eyes cut out, by the even-odd rule. */
const headWithEyes = (form: Form) =>
  ellipse(12, 14, form.head, form.head) +
  ellipse(12 - form.eyeFromMiddle, 14, ...form.eye) +
  ellipse(12 + form.eyeFromMiddle, 14, ...form.eye);

function butterfly(form: Form, fill: string): string {
  const mirrored = 'transform="matrix(-1 0 0 1 24 0)"';
  const wing = `<path d="${wings.join("")}"/>`;
  const antenna = `<path d="${feeler}" fill="none" stroke="${fill}" stroke-width="${feelerWidth}" stroke-linecap="round"/><path d="${feelerTip}"/>`;
  return `<g fill="${fill}">
    <clipPath id="around-head"><path d="${aroundHead(form)}"/></clipPath>
    <g clip-path="url(#around-head)">
      ${wing}
      <g ${mirrored}>${wing}</g>
    </g>
    ${form.feelers ? `${antenna}<g ${mirrored}>${antenna}</g>` : ""}
    <path fill-rule="evenodd" d="${headWithEyes(form)}"/>
  </g>`;
}

// The Tide accent of light mode, its main colour to its second one.
const tide = ["#0B74B8", "#19B8B0"] as const;
const gradient = (id: string, size: number) =>
  `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="${size}" y2="${size}"><stop offset="0" stop-color="${tide[0]}"/><stop offset="1" stop-color="${tide[1]}"/></linearGradient>`;

function svg(size: number, attributes: string, content: string): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" ${attributes}viewBox="0 0 ${size} ${size}">
  <title>Heem</title>
  <!-- ${made} -->
  ${content}
</svg>
`;
}

/** The white butterfly on its tile, `scale` times its canvas of 24 in 96. */
function tile(form: Form, scale: number, corner: number): string {
  const margin = (96 - 24 * scale) / 2;
  return svg(
    96,
    "",
    `<defs>${gradient("tile", 96)}</defs>
  <rect width="96" height="96" rx="${corner}" fill="url(#tile)"/>
  <g transform="translate(${margin} ${margin}) scale(${scale})">
  ${butterfly(form, "#FFFFFF")}
  </g>`,
  );
}

const icon = tile(regular, 3, 22.5);
const iconSmall = tile(small, 3.5, 20);
/** iOS cuts the corners itself, and shows a see-through one as black. */
const iconSquare = tile(regular, 3, 0);

// Android's adaptive icon: 108 wide, of which a launcher shows a shape within
// the middle 72. The wing tips stay inside the circle of that size.
const androidScale = 2.4;
const androidMargin = 54 - 12 * androidScale;
function androidButterfly(): string {
  const path = (data: string, extra = "") =>
    `<path android:pathData="${data}" android:fillColor="#FFFFFF"${extra} />`;
  const antenna = `<path android:pathData="${feeler}" android:strokeColor="#FFFFFF" android:strokeWidth="${feelerWidth}" android:strokeLineCap="round" />
        ${path(feelerTip)}`;
  const mirrored = 'android:scaleX="-1" android:pivotX="12"';
  return android(`<group
        android:translateX="${androidMargin}"
        android:translateY="${androidMargin}"
        android:scaleX="${androidScale}"
        android:scaleY="${androidScale}">
        <group>
            <clip-path android:pathData="${aroundHead(regular)}" />
            ${path(wings.join(""))}
            <group ${mirrored}>
                ${path(wings.join(""))}
            </group>
        </group>
        ${antenna}
        <group ${mirrored}>
        ${antenna}
        </group>
        ${path(headWithEyes(regular), ' android:fillType="evenOdd"')}
    </group>`);
}
function android(content: string): string {
  return `<?xml version="1.0" encoding="utf-8"?>
<!-- ${made} -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    ${content}
</vector>
`;
}
const androidTile = android(`<path android:pathData="M0 0H108V108H0Z">
        <aapt:attr name="android:fillColor">
            <gradient
                android:type="linear"
                android:startX="18"
                android:startY="18"
                android:endX="90"
                android:endY="90"
                android:startColor="${tide[0]}"
                android:endColor="${tide[1]}" />
        </aapt:attr>
    </path>`);
// The one-colour icon is the same drawing: Android takes only its shape.
const adaptive = `<?xml version="1.0" encoding="utf-8"?>
<!-- ${made} -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
`;

function write(path: string, text: string) {
  const file = join(repository, path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, text);
}

/** Draws `drawing` once for each size, so that every size is sharp. */
function pngs(drawing: string, files: Record<number, string>) {
  const folder = mkdtempSync(join(tmpdir(), "heem-icons-"));
  try {
    const source = join(folder, "icon.svg");
    writeFileSync(source, drawing);
    const sizes = Object.keys(files);
    const run = Bun.spawnSync(
      [
        "bunx",
        "tauri",
        "icon",
        source,
        "--output",
        folder,
        ...sizes.flatMap((size) => ["--png", size]),
      ],
      { cwd: client, stderr: "inherit" },
    );
    if (!run.success) throw new Error("tauri icon failed");
    for (const size of sizes) {
      const file = join(repository, files[Number(size)] as string);
      mkdirSync(dirname(file), { recursive: true });
      copyFileSync(join(folder, `${size}x${size}.png`), file);
    }
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

const logo = "packages/assets/logo";
write(`${logo}/icon.svg`, icon);
write(`${logo}/icon-small.svg`, iconSmall);
write(
  `${logo}/icon-mark.svg`,
  svg(
    24,
    "",
    `<defs>${gradient("mark", 24)}</defs>
  ${butterfly(regular, "url(#mark)")}`,
  ),
);
write(
  `${logo}/icon-symbolic.svg`,
  svg(24, 'width="16" height="16" ', butterfly(regular, "currentColor")),
);

const desktop = "apps/client/src-tauri/icons";
pngs(iconSmall, {
  16: `${desktop}/16x16.png`,
  24: `${desktop}/24x24.png`,
  32: `${desktop}/32x32.png`,
});
pngs(icon, {
  48: `${desktop}/48x48.png`,
  64: `${desktop}/64x64.png`,
  128: `${desktop}/128x128.png`,
  256: `${desktop}/256x256.png`,
  512: `${desktop}/icon.png`,
});

const res = "apps/client/src-tauri/gen/android/app/src/main/res";
write(`${res}/drawable/ic_launcher_background.xml`, androidTile);
write(`${res}/drawable/ic_launcher_foreground.xml`, androidButterfly());
write(`${res}/mipmap-anydpi-v26/ic_launcher.xml`, adaptive);

for (const page of ["apps/web-admin/public", "apps/web-voice/public"]) {
  write(`${page}/favicon.svg`, iconSmall);
  pngs(iconSmall, { 32: `${page}/favicon-32.png` });
  pngs(iconSquare, { 180: `${page}/apple-touch-icon.png` });
}
// The icons that the web app's manifest names.
pngs(icon, {
  192: "apps/web-voice/public/app-icon-192.png",
  512: "apps/web-voice/public/app-icon-512.png",
});

// The server's certificate page has no files beside it, so its icon and its
// logo stand in the page itself. Only those two lines are written.
const certificatePage = "apps/server/src/bootstrap/pages/install-page.html";
const address = iconSmall
  .replace(/<!--.*?-->|<title>.*?<\/title>/g, "")
  .replace(/\s+/g, " ")
  .replace(/> </g, "><")
  .trim()
  .replaceAll('"', "'")
  .replaceAll("#", "%23")
  .replaceAll("<", "%3C")
  .replaceAll(">", "%3E");
const page = readFileSync(join(repository, certificatePage), "utf8");
const iconLine = /<link rel="icon" href="[^"]*">/;
const logoLine = /<img class="logo" alt="" src="[^"]*">/;
if (!iconLine.test(page) || !logoLine.test(page))
  throw new Error(`${certificatePage} has no icon line or no logo line`);
write(
  certificatePage,
  page
    .replace(
      iconLine,
      () => `<link rel="icon" href="data:image/svg+xml,${address}">`,
    )
    .replace(
      logoLine,
      () => `<img class="logo" alt="" src="data:image/svg+xml,${address}">`,
    ),
);
