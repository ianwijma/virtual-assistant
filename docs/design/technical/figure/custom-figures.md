# Custom figures

How a household adds a figure of its own, where it is kept and who can use
it. Part of [the figure framework](README.md). What is in the file is in
[the figure file format](figure-format.md), and how the pages look is in
[the admin panel](../../visual/admin-panel.md#figures-and-voices).

Status: agreed by the owner on 2 January 2027. Nothing here is built yet.
The names of the tables and the messages are reviewed in the pull request
that builds them.

## How a figure is added

```text
 admin's browser                    server                        devices
 ───────────────                    ──────                        ───────
 choose a file        ── upload ─▶  check the file
                                    (figure-check)
 see it move, read    ◀─ result ──  name, author, licence,
 its tags, warnings                 tags, warnings, errors
 Add                  ── confirm ▶  give it an id, pack it,  ──▶  fetch it once,
                      ── picture ▶  keep it                       by its hash
```

1. **The admin chooses a `.vfigure` file** on the page "Figures", at most
   50 MB.
2. **The server checks it** with the same `figure-check` that the makers of
   figures use. Nothing is kept yet: the file waits in a folder for an hour
   at most.
3. **The admin reviews it:** the figure moves, drawn by the figure view of
   every client. The page shows its name, author, licence, looks, and every
   tag with the text the AI model gets. Each tag can be played, and switched
   off.
4. **On Add the server keeps it.** It packs the figure again in its own
   form: an id of its own, only the files the manifest names, stored without
   compression. So a device needs no change, and a file that came in is
   never passed on as it was.
5. **The browser makes the still pictures** that are missing, with the same
   figure view, and sends them along.

**A newer version** is added on the page of the figure with "Replace", with
the same review. The assistants keep it, and the devices fetch the new one
by its hash. A look that no longer exists falls back to the first. A tag
that was switched off stays off.

## Who can use it

- **Every figure is for the whole household.** Each assistant can have it,
  also a member's own.
- **Only an admin adds, replaces and removes a figure.** A member chooses
  one for their own assistant.
- **A figure never leaves the household,** and the project never publishes
  it.

**Removing one** names the assistants that use it and asks first. Those
assistants then show the sound wave, until somebody chooses another figure.
The three figures that come with Heem cannot be removed.

## The checks

An error refuses the file and says what to do. A warning is shown, and the
admin decides. These are added to what
[the check tool](figure-data.md#the-check-tool) checks for every figure.

| Area | Error | Warning |
|---|---|---|
| File | Not a `.vfigure` file; over 50 MB; over 200 MB unpacked; over 500 files; a path that leaves the folder; the same name twice | |
| Manifest | A required field is missing; a newer `format`; a file it names is not there | A file that nothing names. It is left out |
| Model | Not VRM 1.0; a required bone is missing; no `aa` for the mouth, or no `blink`; compressed in a way we cannot read (Draco, meshopt, KTX2) | Over the budget of 10,000 triangles; a texture over 2,048 pixels |
| Tags | Over 20; a text is missing or too long; a system name; something it plays is not there | |
| Licence | | The terms do not allow this use, or the file and the model disagree. The admin confirms, and that is kept |

- **When a model is so heavy that it is refused** is set after a test on the
  oldest tablet here. Until then it is a warning only. Models from VRoid
  Studio have 15,000 to 40,000 triangles.
- **The texts of the tags go to the AI model,** so a file from a stranger
  could carry instructions in them. They are one line, at most 120
  characters, and the admin reads them before Add.
- **The sign-in is checked before the file is read,** and the size while it
  comes in. The number of nodes in a model is capped, since reading one
  today takes time that grows with its square.

**A model of the older kind, VRM 0.x, is refused at first.** The page says
"This is a VRM 0.x model. Export it as VRM 1.0 and try again." VRoid Studio
writes both. Later such a model is drawn as it is, without converting:
three-vrm already reads it, and our side then has to find its bones and turn
its clips around. No library was found that converts one outside Unity and
Blender.

## How it is kept

Like the pictures of a [wallpaper gallery](../server/wallpapers.md): the
bytes in a file of the data folder, a row in a table.

**`household_figures`:** one row for each figure that was added.

| Column | What it holds |
|---|---|
| `figure_id` | The key, made by the server. What `assistants.figure_id` holds |
| `figure_name` | The name, which an admin can change |
| `author_name`, `licence_name`, `source_address` | From the file |
| `figure_version` | From the file |
| `package_hash` | The SHA-256 of the packed figure |
| `package_file_name` | The file in the folder `figures` |
| `added_by_person_id`, `added_at` | Who, and when |
| `terms_confirmed_by_person_id` | Who confirmed the terms. Empty when nothing had to be confirmed |

**`household_figure_hidden_tags`:** one row for each tag an admin switched
off: `figure_id`, `tag_name`. The AI model is not told such a tag. It can be
switched on again on the page of the figure.

- **The tags and looks are not copied into tables.** They are read from the
  package when the server starts and when one is added, and kept in memory.
- **The catalog of figures** holds the three that come with Heem and the
  rows of this table. It can change while the server runs.
- **Devices are told** with the message that already tells them about a
  changed figure (`figure_files.assistant_figures`).

**New messages,** in a file of their own in the protocol crate:

| Message | What it does |
|---|---|
| `admin.list_figures` | Every figure: id, name, hash, looks with their labels, tags, author, licence, the assistants that use it |
| `admin.add_figure` | Keeps a checked upload, with the tags that are switched off |
| `admin.change_figure`, `admin.remove_figure` | Another name or other tags switched off; removing |

| Address | What it does |
|---|---|
| `POST /figures/uploads` | Takes a file and answers with the result of the check |
| `PUT /figures/uploads/{upload_key}/previews/{name}` | Takes a picture the browser made |
| `GET /figures/{package_hash}.zip` | As now, for the admin panel too |

The list is also for members, since they choose a figure for their own
assistant.

## Verified and assumed

Verified in the code on 2 January 2027:

- A device fetches, checks and keeps any package by its hash. It needs no
  change for a figure it has not seen before.
- A figure that is not in the catalog already becomes the sound wave.
- The catalog is fixed and built into the server, the prompt reads three
  fixed manifests, and the admin panel has its own list and its own copies
  of the packages.

Assumed:

- That a model of 15,000 to 40,000 triangles is usable on a tablet of some
  years old.
- That every browser can make the still picture as WebP. Where it cannot,
  it sends PNG.

## Later

- A page to change the texts of a tag.
- VRM 0.x models.
- Walking, and a reaction to events such as a notification.
- Compressed textures and models.

## Open questions

None at the moment.
