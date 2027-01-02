# The plan for your own assistant

How a household gets voices and figures of its own, in two threads. The
design is in
[voice cloning](design/technical/voice/voice-cloning.md),
[the figure file format](design/technical/figure/figure-format.md),
[custom figures](design/technical/figure/custom-figures.md) and
[the admin panel](design/visual/admin-panel.md#figures-and-voices).

Status: a plan. The owner starts both threads. The owner's answers are
decisions 2871 to 2891, 2899 and 2900.

## The two threads

```text
 Voices    1 Pages ─────────────────┐
           2 Cloning on the server ─┴─▶ 3 Cloning in the panel ─┐
                                                                ▼
 Figures   4 Figure file ──▶ 5 Figures on the server ──▶ 6 Figures in the panel ──▶ 7 The kit
```

Each part is a pull request of its own, or a few when it is large. A part
starts when the parts it needs are merged.

| Thread | Part | What the household gets | Needs |
|---|---|---|---|
| Voices | [1. Pages](#1-pages) | A clear assistant page, and Talking and Listening | |
| Voices | [2. Cloning on the server](#2-cloning-on-the-server) | Nothing to see yet | |
| Voices | [3. Cloning in the panel](#3-cloning-in-the-panel) | **Clone a voice and give it to an assistant** | 1, 2 |
| Figures | [4. Figure file](#4-figure-file) | Nothing to see yet | |
| Figures | [5. Figures on the server](#5-figures-on-the-server) | Nothing to see yet | 4 |
| Figures | [6. Figures in the panel](#6-figures-in-the-panel) | **Add a figure and give it to an assistant** | 1, 3, 5 |
| Figures | [7. The kit](#7-the-kit) | **Make a figure with an AI agent or by hand,** and the cook as the first | 6 |

- **The two threads can run at the same time.** Part 6 works on the same
  assistant page as the voices, so it waits until part 3 is merged.
- **Parts 1, 2 and 5 each change a few lines of the server's addresses,** in
  `apps/server/src/bootstrap`. Whoever merges second brings in the other's
  lines.
- **When only one runs, the voices come first.** They need the least new
  code, and both companies were tried already.

What the owner does along the way:

| Part | What |
|---|---|
| 2 and 5 | Reviews the names of the tables, in the pull request |
| 3 | Approves a picture of what a cloned voice opens, before it is built |
| 3 | Uploads a real voice, and judges how much it sounds like the person |
| 6 | Looks at a figure of their own on the oldest tablet |
| 7 | Chooses the look of the cook from pictures, then has an agent make it with the kit |

## Voices

### 1. Pages

- The group "Identity" on the page of an assistant becomes Name, Figure,
  Voice and Character. The figures are picture tiles.
- The page Speech becomes Talking and Listening, each with its own save bar
  and its own unsaved changes. The server's list of pages
  (`PANEL_PAGES`) changes with it.
- A key of ElevenLabs can be given on either page.

No change in the database or the protocol.

Owns: `apps/web-admin/src/pages/assistants`,
`apps/web-admin/src/pages/speech`, `apps/web-admin/src/frame`.

Done when: both pages and the assistant page look as in
[the pictures](design/visual/admin-panel.md#figures-and-voices), and every
setting of the old page can be found and saved.

### 2. Cloning on the server

- An interface beside the one that speaks: make a voice, list own voices,
  remove a voice. ElevenLabs and Cartesia behind it.
- The tables, with the recordings in one of them, and the address that takes
  a recording.
- The list asks for own voices first. A member gets a list of the cloned
  voices only.
- A member may store a cloned voice that is ready for their own assistant,
  and no other cloud voice. They can play it with a fixed sentence.

Owns: `crates/voice/src/cloud`, `apps/server/src/voice`, the voice part of
`apps/server/src/admin/speech.rs` and `apps/server/src/admin/assistants.rs`,
a migration folder of its own, a file of its own in the protocol crate.

Done when: with a real key at each company a voice is made from a recording,
speaks a sentence with word times, and is removed again. Once, with a
made-up voice, as in
[the test](design/technical/voice/voice-cloning.md#verified-and-assumed).
With fakes: one company refuses and the other does not, an answer that comes
late leaves one voice and no double at the company, and a voice that is
being removed can be chosen nowhere, by an undo neither.

### 3. Cloning in the panel

- The sheet with four steps, with recording and uploading.
- The group "Cloned voices" on Talking, and what a row opens. That part has
  no picture yet, so it gets one before it is built.
- "Clone a voice" on the page of an assistant.
- The checkbox without a line through its words.

Owns: `apps/web-admin/src/pages/talking`, the checkbox in `packages/ui`.

Done when: an admin records themselves in the browser, makes the voice at
both companies, and an assistant answers with it. The same works with
uploaded files, at one company. A member plays that voice and chooses it for
their own assistant. The owner judges how much it sounds like the person.

## Figures

### 4. Figure file

- The new fields of `figure.toml`, and the changes under
  [what changes in our code](design/technical/figure/figure-format.md#what-changes-in-our-code)
  that are in the `figure` crate.
- `figure-check`, with its errors in words and as JSON, run in CI for our
  three figures.
- Limits against a harmful file, as in
  [the checks](design/technical/figure/custom-figures.md#the-checks).
- A small example figure that is not one of our three, with a tag of its
  own. Parts 5 and 6 test with it, and the kit starts from it.
- That tag takes out a small object, such as a spoon, and puts it away again,
  as in
  [the format](design/technical/figure/figure-format.md#an-object-in-the-hand).

Owns: `crates/figure`, `figures/*/figure.toml`, the packages of the three
figures, `figures/example`.

Done when: our three figures pass, and a set of small broken files is each
refused with a sentence that says what to do.

### 5. Figures on the server

- The tables, the folder, the upload with its check, and a catalog that can
  change while the server runs.
- The tags in the prompt come from the figure's own file, without those that
  are switched off. The limit of 20 in
  `crates/core/src/character/catalogue.rs` goes.
- The messages that list, add, replace, change and remove figures, with a
  list for members.

Owns: `apps/server/src/figures`, the part of
`apps/server/src/bootstrap/voice_session.rs` that offers tags, a migration
folder of its own, a file of its own in the protocol crate. It wires its
addresses and the catalog in `apps/server/src/bootstrap` and
`apps/server/src/connection/session.rs`, in a small pull request of its own.

Done when: the example figure is added through the server's addresses, a
device that is connected and one that connects later both fetch it, and the
assistant plays its own tag in an answer.

### 6. Figures in the panel

- The Figures page, the review before adding, replacing and removing.
- The panel's own list of figures and its copies of the packages go; it asks
  the server.
- The still pictures a figure lacks are made in the browser.
- The entry "Figures" in the side bar, and its address in the server's list
  of pages.

Owns: `apps/web-admin/src/pages/figures`, the figure tiles on the page of an
assistant, the entry in `apps/web-admin/src/frame`.

Done when: the example figure is added on the page, chosen for an assistant,
and seen on a tablet and a phone.

### 7. The kit

- The format as one document for people and agents, the example, the
  animations, the instructions for an agent, and the picture of every tag.
- The download on the Figures page, and how the server hands it out.
- The first figure made with it is a cook for the kitchen: a cosy little
  animal in the style of Animal Crossing, of our own design. An agent makes
  it with the kit alone, without our repository. What goes wrong there is
  mended in the kit.
  1. Three or four different animals as pictures. The owner chooses one.
  2. The model and its animations, until the check and the sheet are good.
  3. The owner adds it on the Figures page and gives it to an assistant.
- The cook plays its tags in an answer. A figure that moves by itself when a
  timer goes off is not in this plan.

The tags of the cook, to start from: the nine common ones, `wave`, and six of
its own.

| Tag | What it does | When | In its hand |
|---|---|---|---|
| `stir` | Stirs in a pan | Explaining how to cook or mix something | Pan and spoon |
| `taste` | Takes a small taste and thinks about it | Talking about flavour or seasoning | Spoon |
| `chop` | Chops quickly | Explaining how to cut or prepare something | Knife |
| `serve` | Holds out a plate | Suggesting a dish, or finishing a recipe | Plate |
| `too-hot` | Shakes its hand and blows on it | Warning about something hot | |
| `dish-ready` | Throws its arms up, proud | The food is done, or somebody cooked well | |

Owns: a new folder `figures/kit`, the download on
`apps/web-admin/src/pages/figures`.

Done when: the cook passes `figure-check`, is added to the owner's household
on the Figures page, and stirs and tastes in an answer about cooking.

The kitchen itself is not needed for this. The cook is a figure like any
other, and the kitchen has a plan of its own.

## Beside the plan for the third feedback

Some threads of [that plan](feedback-plan.md#the-threads) work in the same
files. Each pair runs one after the other, in either order.

| This plan | The third feedback | The same files |
|---|---|---|
| 1. Pages | 6. Who speaks, and the speech model | `apps/web-admin/src/pages/speech` |
| 1. Pages, 6. Figures in the panel | 3. Names and guests | `apps/web-admin/src/pages/assistants` |
| 1. Pages, 6. Figures in the panel | 4. Reports without friction | `apps/web-admin/src/frame` |
| 2. Cloning on the server | 1. Goodbye and corrections | `crates/voice/src/cloud` |
| 5. Figures on the server | 1. Goodbye and corrections, 6. Who speaks | `apps/server/src/bootstrap/voice_session.rs` |

## Not in this plan

Professional voices, cloning on the home server, VRM 0.x models, walking,
reactions to events, and a page to change the texts of a tag.

## To test on a device

- One model of 15,000 to 40,000 triangles on the oldest tablet here. It
  decides when a model is refused. In part 6.
- The first sentence of a new voice at ElevenLabs took 4.3 seconds, once. In
  part 2 it is measured again. If it stays slow, the server says one
  sentence after making the voice.
