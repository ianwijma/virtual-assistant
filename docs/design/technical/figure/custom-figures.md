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
 choose a file        ── upload ─▶  check it, pack it again,
                                    set it aside
 see it move, read    ◀─ result ──  name, author, licence,
 its tags, warnings   ◀─ package ─  tags, warnings, errors
 (makes the pictures
  that are missing)   ── pictures▶  put them in
 Add                  ── confirm ▶  publish it in one step   ──▶  fetch it once,
                                                                  by its hash
```

1. **The admin chooses a `.vfigure` file** on the page "Figures", at most
   50 MB.
2. **The server checks it** with the same `figure-check` that the makers of
   figures use, and packs it again in its own form: an id of its own, only
   the files the manifest names, stored without compression. So a device
   needs no change, and a file that came in is never passed on as it was.
3. **It is set aside, not added yet.** Only the admin who sent it can read
   it, by an upload key. It goes after an hour, when the admin cancels, and
   at every start of the server.
4. **The admin reviews it:** the figure moves, drawn from the packed file by
   the figure view of every client. The page shows its name, author,
   licence, looks, and every tag with its name and the exact text the AI
   model gets. Each tag can be played, and switched off.
5. **The browser makes the still pictures** that are missing, with the same
   figure view, and sends them before Add.
6. **Add publishes it in one step:** the file with its pictures gets its
   hash and its row. When that fails, nothing is added.

**A newer version** is added on the page of the figure with "Replace", along
the same way. The old one stays in use until the last step. The assistants
keep the figure, and the devices fetch the new one by its hash. A look that
no longer exists falls back to the first. A tag that was switched off stays
off.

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

[The check tool](figure-data.md#the-check-tool) checks every figure, ours
too: the manifest, the bones, the face, the clips, the tags and the looks.
An error refuses the file and says what to do. A warning is shown, and the
admin decides. For a file that comes from outside, these are added:

| Area | Error | Warning |
|---|---|---|
| File | Not a `.vfigure` file; over 50 MB, packed or unpacked, or with its still pictures; over 500 files; a path that leaves the folder; the same name twice | A file that nothing names. It is left out |
| Model and animations | The model is not VRM 1.0, or an animation not VRM Animation 1.0; compressed in a way we cannot read (Draco, meshopt, KTX2); a picture or data outside the file, by an address; over 2,000 nodes | |
| Every picture: in the model, of a look, and the still ones | Not PNG, JPEG or WebP; over 4,096 pixels; the pictures that are loaded together, those of the model with the largest choice of every option, over 300 MB when unpacked for the graphics card | Over 2,048 pixels |
| Licence | | The terms do not allow this use, or the file and the model disagree. The admin confirms, and that is kept |

- **Sizes are counted while reading,** not taken from what the file says
  about itself. The sign-in is checked before the file is read.
- **The checks come before the browser draws anything.** A picture the
  browser sends is checked too, and Add and Replace check the finished file
  once more.
- **50 MB is also the limit of the file a device fetches,** and that one is
  not compressed. So the unpacked size counts.
- **The names and the texts of the tags go to the AI model,** so a file from
  a stranger could carry instructions in them. The
  [rules for tags](figure-format.md#what-it-can-do-the-tags) keep them
  short, on one line and without brackets. The prompt gives them as a
  description of the figure, not as instructions, and the admin reads
  exactly those lines before Add.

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
off, with `figure_id` and `tag_name` as the key together. The AI model is
not told such a tag. It can be switched on again on the page of the figure.

- **The tags and looks are not copied into tables.** They are read from the
  package when the server starts and when one is added, and kept in memory.
- **The catalog of figures** holds the three that come with Heem and the
  rows of this table. It can change while the server runs.
- **Devices are told** with the message that already tells them about a
  changed figure (`figure_files.assistant_figures`).

**New messages,** in a file of their own in the protocol crate:

| Message | What it does |
|---|---|
| `figures.list` | For everyone who may choose a figure: id, name, hash, and the looks with their labels and pictures |
| `admin.list_figures` | For an admin, also the tags, those switched off, author, licence, version and the assistants that use it |
| `admin.add_figure` | Publishes an upload as a new figure, with the tags that are switched off |
| `admin.replace_figure` | Publishes an upload as the newer version of a figure |
| `admin.change_figure`, `admin.remove_figure` | Another name or other tags switched off; removing |

A member does not learn which assistants use a figure, since they do not see
the household's assistants.

| Address | Who | What it does |
|---|---|---|
| `POST /figures/uploads` | Admin | Takes a file, and answers with the upload key and the result of the check |
| `GET /figures/uploads/{upload_key}.zip` | The admin who sent it | The packed figure, for the review |
| `PUT /figures/uploads/{upload_key}/previews/{name}` | The admin who sent it | Takes a picture the browser made. WebP or PNG, at most 200 KB |
| `DELETE /figures/uploads/{upload_key}` | The admin who sent it | Cancels |
| `GET /figures/{package_hash}.zip` | As now | Also for the admin panel |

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
