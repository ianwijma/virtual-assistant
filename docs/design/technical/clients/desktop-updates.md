# Updates of the desktop client

How the desktop client finds a newer version of itself, shows it and
installs it. Part of [the clients](README.md). The updates of the server
are in [the server](../server/README.md#installing-and-updating).

Status: draft. The parts under "Design" are as the owner asked for them on
29 December 2026.

## Design

- **The app looks for a new version once an hour,** on the project's
  GitHub releases page.
- **A new version shows in two places:** in the launcher, between the
  Overview chip and the assistant's chip, and in the settings, as a bar at
  the top that pushes the content down.
- **Both open the same update screen in the launcher.** The button in the
  settings opens the launcher on that screen.
- **The update screen shows** the version that is installed, the new
  version, and what is new in every release between the two, with the
  newest on top. The words come from the releases page.
- **"Upgrade" on that screen does the whole upgrade** and brings the
  person to the new version.
- **A setting allows release candidates.** It starts on when the first
  version a person installs is a release candidate.

## Verified

On 29 December 2026:

- **Eddy, the installer of Pop!_OS, shows "Uninstall" for a newer release
  candidate.** It does not compare versions as `dpkg` does. It drops
  everything after a `~`, so `0.0.1~rc.6` and `0.0.1~rc.7` are the same
  version to it. Read in its source, `compare_versions` in
  `src/Package.vala`.
- **`packaging/desktop/deb-version.sh` writes that `~`.**
- **Eddy compares the parts between the dots as text,** so `rc.10` comes
  before `rc.9`.
- **A version without `~` counts as older than one with it** in Eddy. The
  first package with another form of version shows "Downgrade" there once.
  That button installs the package all the same.
- **The form `0.0.1-0.rc.008`,** and `0.0.1-1` for a release, orders well
  in `dpkg` and in Eddy: from candidate to candidate, over `rc.10`, and
  from the last candidate to its release. Checked with
  `dpkg --compare-versions` and with Eddy's rule written out. Not yet
  tried in Eddy itself.
- **Eddy still takes `0.0.10` for older than `0.0.9`.** No form of version
  that people can read solves that. The update inside the app does not
  have this fault.

## Open questions

- What does the new version look like in the launcher: a round icon
  between the Overview and the assistant, a chip with the word "Update"
  there, or a bar under the chips?
- Is the update screen one column in the small launcher, or two columns in
  a wide one?
- Does the bar in the settings go over the whole window, or over the page
  only?
- Where is the switch for release candidates: in a group "Updates" of its
  own, or in "About"?
- What does the changelog show: the list of changes, tidied; a short
  summary written for each release; or the whole release page?
- How does the app know that an update is real, while the packages are not
  signed? See [repository](../repository.md).
- How does an upgrade run?
  Suggested answer: download with a progress bar and Cancel, then the
  computer's own password question for a `.deb`, then Heem restarts by
  itself. When it fails, a red bar says so and the old version keeps
  working.
- What does the update screen say when the home server is older than the
  new version?
  Suggested answer: one line above the button, "Your home server runs
  0.0.1-rc.6. Update it too." The upgrade is not held back.
- Does the AppImage update itself too?
  Suggested answer: yes. It replaces its own file, without a password.
- What happens when a person switches release candidates off while one is
  installed?
  Suggested answer: it stays, and the next release that is newer is
  offered. Heem never goes back to an older version by itself.
- Which version does the `.deb` carry?
  Suggested answer: `0.0.1-0.rc.008` for a candidate and `0.0.1-1` for a
  release. The installer of Pop!_OS says "Downgrade" once, at the first
  package with this form, and "Update" from then on.
