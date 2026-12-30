# Review tools

Scripts that do the mechanical part of a figure review: build, check,
inventory, render the review sheets, compare with the round before. An
agent starts one command and waits. The reviewer then judges from the
sheets and numbers and does not write audit or render scripts of its own.

The tools read the built files (`<id>.blend`, `<id>.vrm`, `clips/*.vrma`,
`figure.toml`). They do not import `figures/common` or a figure's
`build.py`, so a change in the build library does not break them.

## One review round

```sh
python3 figures/tools/review.py all --round 2             # every figure
python3 figures/tools/review.py bee --round 2 --scale 0.5 # one figure, half-size sheets
python3 figures/tools/review.py all --round 2 --steps pack --only face,walk
```

Steps, all by default: `build,validate,export` (the figure's own
`build.py`), `external`, `pack`, `inventory`, `checks`, `compare`.
Figures run in parallel, `--jobs` Blender processes at once (3 by
default). A step that fails for one figure does not stop the others.

Results:

```text
figures/out/rounds/round-N/summary.md    start here: steps, checks, every sheet with its path
figures/out/rounds/findings.json         the findings list of all rounds
figures/out/<id>/rounds/round-N/
  sheets/*.png      the review sheets
  checks.md, .json  measured checks, pass or fail against a threshold
  inventory.md, .json  everything in the exported files
  external.json     glTF Validator and three-vrm
  compare/          against round N-1 (from round 2 on)
  log/              the output of every step
```

## The sheets

`turnaround`, `poses` (pointing high, across and behind, looking up and
down, hands together, wave), `limits` (each declared joint limit),
`face-expressions`, `face-inbetweens` (0.3, 0.5, 0.7), `face-combos`
(blink with happy, a mouth shape with happy, and so on), `face-angles`
(side and below), `small` (64, 128 and 256 px), `walk` (side view with a
floor line), `parts` (wings, gills, tail at their extremes), `clips-still`
and one strip per clip.

The renderer jitters every shadow, casts 3 shadow rays through a soft
filter, and draws see-through (non cut-out) materials blended in their
faces' order, as glTF `BLEND` does, so neither shadow grain nor dithered
wings look like texture noise (R4-11).

Tiles are cached by the `.blend`'s modification time, so `--steps pack`
on an unchanged build is quick, and a rebuild renders everything again.
Blender has crashed late in long render runs on the development machine;
`review.py` restarts the render up to three times and carries on from the
cached tiles.

## The checks

`checks.py` has its thresholds in one table at the top. Budgets come from
the design (`docs/design/technical/figure/rendering.md`). A threshold
marked **P** (provisional) is the bar of the first expert review, not a
design decision: it tells a builder what a reviewer will object to.

It measures, among others: the head's share of the height, how high a
hand reaches, the look-up range, foot lift and sinking into the floor in
the walk and in every clip, materials, draws and triangles against the
budgets, expressions that block the mouth or the blink, new mesh contacts
at the joint limits, springs without gravity or keyed by a clip, hand
colliders, wing-beat frames, eye and mouth size at 64 px, and how much of
a texture is used.

Builders run `--steps build,export,inventory,checks` (under a minute per
figure) before they ask for a review.

## Findings and comparison

```sh
python3 figures/tools/compare.py findings add findings-round-2.json --round 2
python3 figures/tools/compare.py findings set R1-04 --status fixed --note "head 52% of height" --round 2
python3 figures/tools/compare.py findings list --figure bee
python3 figures/tools/compare.py all --round 2
```

The format of a finding is in the docstring of `compare.py`. A finding
may name the check that settles it (`check`) and the sheets that show it
(`sheets`). The comparison writes side-by-side sheets (before, after,
difference), `checks-diff.md` with regressions first, `inventory-diff.md`
and `verify.md`, the findings still to verify with their before and after.
A later reviewer starts from `verify.md`. Compare rounds rendered at the
same `--scale`.

## Outside checks

```sh
(cd figures/tools/external && npm ci)    # once
node figures/tools/external/check.mjs figures/out/bee --json external.json
```

The Khronos glTF Validator on every file, and three.js with three-vrm
loading the model and binding every clip, at the versions in
`docs/design/technical/figure/standards.md`.

## The still pictures

```sh
bun run --filter @heem/figure-view wasm:build    # once, and after a change to the figure crate
bun figures/tools/stills/make.mjs                # every figure, or name them: bee butterfly
bun figures/tools/stills/make.mjs --sheet /tmp/stills.png    # also one sheet of them all
```

Draws the still picture of every choice that has a `preview` in
`figure.toml`, writes it to `figures/<id>/previews/` and packs the figure
again; the other files in the package stay as they are. The pictures come
from the committed package, so pack a new build with `figure-pack` first.
For a new choice, add its `preview` line after that first pack: a named
picture that is missing stops the pack. It uses the live figure's renderer
in Playwright's headless Chromium, drawing in software. The same package
and the same Chromium give the same files. `STILLS_CHROMIUM=<path>` uses
another Chromium.

## The review film

```sh
python3 figures/tools/video.py bee --jobs 4
python3 figures/tools/video.py all --sheet-only    # only the contact sheets
```

Renders the frames of the film with several Blender processes, restarts
one that dies, encodes (system `ffmpeg` when there is one, Blender
otherwise) and writes `out/<id>/video/<id>-contact.png`, sampled frames
with their time and clip name, for a reviewer that cannot play video. It
uses the `--video-frames a:b` option of the build's video step.
