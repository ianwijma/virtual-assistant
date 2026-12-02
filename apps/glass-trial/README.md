# The glass trial

The first build task: the launcher with the glass drawn in two ways, the
figure and a long list, in Tauri 2. It is temporary. It is removed once
the owner has chosen how the glass is drawn on Linux. See
[the first build task](../../docs/design/technical/clients/desktop.md#the-first-build-task).

## Run it

Download it from the release candidate on GitHub's releases page.

| File | How to run it |
|---|---|
| `heem-glass-trial-…-x86_64.deb` | `sudo apt install ./heem-glass-trial-*.deb`, then `heem-glass-trial`. It uses the machine's own WebKitGTK |
| `heem-glass-trial-…-x86_64.AppImage` | `chmod +x` it and run it. It carries its own WebKitGTK |

Start it with `--opaque` when the window is blank or flickers: a
see-through window is unreliable on an NVIDIA card.

## What to look at

| Key | Shows |
|---|---|
| F1 | The way of drawing: (a) glass with CSS `backdrop-filter`, for whatever scene is shown |
| F2 | The way of drawing: (b) glass drawn by one canvas on the graphics card |
| F3 | The scene: switches between the launcher and the test page "glass over the figure" (a large figure, a draggable panel, a small menu and a bar). It is drawn in both ways |
| F4 | The talk layout, with the figure on the left |
| F5 | Light and dark |
| F6 | The glass level: clear, thicker, solid |
| F7 | Background: "Ours" or "See-through", in both scenes and both ways. See-through has no backdrop of our own, so your desktop shows through the glass. The glass keeps its blur, but it can only blur what is drawn in the window (figure, list, other glass), not the desktop: GNOME 42 on X11 has no blur behind a window. Disabled with `--opaque` |
| Alt L | Look of the launcher's panel: "Launcher" (the thicker tint, as designed) or "Thin" (the thin tint of the panels on the test page) |
| Alt M | Test "Move": the panel (test page) or the F9 menu (launcher) moves by itself in a slow loop across the figure, in both ways |
| Alt T | Test "Type test": types 30 keys into the search field at a steady pace, then shows the median and p95 of key→results for each way, until the next run. Run it in F1 and in F2 |
| F8 | The numbers: the page's frames per second, in F2 also the canvas's own draws per second and the CPU time of a draw call, the time from a key press to the first frame painted after its results, the time to the first frame |
| F9 | The launcher: a small draggable glass menu over the figure, in both ways (in F2 drawn after the figure and blurring it) |
| Ctrl K | The action panel: glass over the list |
| Alt 1, 2, 3 | The figure idles, listens, thinks |
| Alt S | The figure speaks: its mouth follows the sound |

To compare glass over the figure, press F3, then switch F1 / F2, and drag
the panel. Its position stays when you switch.

## What to compare

1. Over the figure, F1 against F2, with Background "See-through": does the
   canvas glass look as good as the CSS glass? Light and dark (F5).
2. Launcher, Background "See-through", Look "Thin" against "Launcher": does
   the desktop shine through well enough, and is the text still readable?
3. Move (Alt M) in both ways: any lag, stale pixels or flicker in the blur
   of the figure under the moving glass?
4. Type test (Alt T) in both ways: the median and p95 numbers, and whether
   the window keeps its frame rate while typing (the HUD, F8).
5. Does the window stay see-through and steady for a minute (no flicker)?

Type in the search field to filter the 100,000 rows. F1 and F2 show the
same launcher: the query, selection, scroll and action panel stay when you
switch.

## Build it

```sh
bun install
cd apps/glass-trial
bun run tauri dev      # add `-- -- --opaque` for a window that is not see-through
bun run tauri build    # a .deb and an AppImage, in src-tauri/target/release/bundle
```

- The Rust crate in `src-tauri` stands outside the Cargo workspace, with
  its own `Cargo.lock`, so the checks of the workspace do not need the
  libraries of Tauri yet.
- `public/figure` holds a built copy of the axolotl. See its `README.md`.
