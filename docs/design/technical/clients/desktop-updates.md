# Updates of the desktop client

How the desktop client finds a newer version of itself, shows it and
installs it. Part of [the clients](README.md). The updates of the server
are in [the server](../server/README.md#installing-and-updating).

Status: agreed.

## Design

### Finding a new version

- **The app looks when it starts and then once an hour,** on the
  project's GitHub releases page. It asks GitHub itself, so it also works
  while the home server is away.
- **A setting allows release candidates.** Until a person has moved the
  switch, it is on when the installed version is a release candidate and
  off when it is a release. Once moved, it stays as the person left it.
- **Switching it off never goes back to an older version.** An installed
  candidate stays, and the next release that is newer is offered.
- **A development build does not look for versions,** and neither does an
  app that was not installed from the `.deb` or started as an AppImage.

### Where it shows

- **In the launcher, as a bar under the chips.** It says "Heem 0.0.1-rc.7
  is ready", has the button "See what is new", and pushes the list down.
- **In the settings, as a bar over the whole window.** It has the button
  "Upgrade". The menu and the page both move down. The button opens the
  launcher on the update screen.
- **The settings have a group "Updates",** above "About": the installed
  version with the time of the last look and "Check now", and the switch
  "Release candidates".

### The update screen

- **It is a view of the launcher in one column,** at the launcher's own
  size.
- **On top are the installed and the new version.** Under them is what
  changed in every release between the two, the newest on top. At the
  bottom is the button "Upgrade".
- **The changes are the list of the release page, tidied:** the commit
  titles without their numbers, and without the lines that say nothing to
  a person, such as "Record decisions". The files and checksums of the
  page are left out.
- **Each change shows once,** at the first release that has it. A stable
  release lists everything since the last stable one, also what its
  candidates already had.
- **When the home server is older than the new version,** a red line above
  the button says "Your home server runs 0.0.1-rc.6. Update it too." The
  button then says "Upgrade anyway", in the warning colour. The upgrade is
  not held back.
- **(reading) Enter in the search line is the button,** as in the other views
  of the launcher. It does nothing while the home server is older: that
  upgrade takes the button itself.

### Upgrading

1. The app downloads the package. The button's place shows how far it is,
   with "Cancel".
2. It checks the package, see below.
3. It installs the package:

   | Form | How |
   |---|---|
   | `.deb` | The computer asks for the person's password (polkit). A small script of the package, which only root can change, then copies the file, checks the copy itself and installs it with `apt-get` |
   | AppImage | It replaces its own file in one step. No password |

4. Heem restarts by itself.

When a step fails, a red bar says "The update was not installed. Heem
still works as before.", with "Try again".

### Is it real

- **The checksum that GitHub keeps for the file must match,** and so must
  the `.sha256` file next to it. A file that does not match is deleted.
- **The script that installs a `.deb` trusts nobody's word.** It gets the
  checksum from GitHub itself, and takes only the package `heem`, in a
  version newer than the installed one. Another program cannot use Heem's
  password question to install something else.
- **The app downloads from GitHub's own addresses only,** over HTTPS, also
  after a redirect. The script asks GitHub over HTTPS too, and goes where
  GitHub sends it.
- **The packages are not signed yet.** Whoever takes over the GitHub
  account could therefore send an update to every computer. A signature is
  added when the releases are signed. See
  [repository](../repository.md).

### The version of the `.deb`

- **A candidate is `0.0.1-0.rc.008`, a release is `0.0.1-1`.** Both `dpkg`
  and Eddy, the installer of Pop!_OS, then see each next version as newer.
- **There is no `~` in it.** Eddy drops everything after a `~`. It took
  `0.0.1~rc.6` and `0.0.1~rc.7` for the same version, and showed only
  "Uninstall".
- **The number has zeros in front, to three digits.** Eddy compares the
  parts between the dots as text, so `rc.10` would come before `rc.9`.
- **The first package with this form shows "Downgrade" in Eddy,** once,
  since the installed one still has the `~`. That button installs the
  package all the same.

## Verified and assumed

- Verified on 29 December 2026, in Eddy's source (`compare_versions` in
  `src/Package.vala`): how Eddy compares versions, and that "Downgrade"
  installs the package.
- Verified with `dpkg --compare-versions` and with Eddy's rule written
  out: the new form orders well from candidate to candidate, over `rc.10`,
  and from the last candidate to its release.
- Verified in containers of Ubuntu 22.04 and 24.04, with small packages: the
  install script run with `pkexec` goes from `0.0.1~rc.7` over `rc.10` to the
  release, and brings in a new dependency. It refuses another package under
  Heem's name, a version that was never released, an older version, a link
  and a pipe.
- Verified by itself: the step that restarts Heem waits for the old process,
  also for one that does not want to end.
- Verified against GitHub: rc.7 is found from rc.5, downloaded and checked.
- Assumed: the same in Eddy itself. It was not tried there yet.
- Assumed: the password question on a real desktop, and the whole restart
  after it. They were not tried yet.
- Not built: a way back when a new AppImage does not start on a computer
  ([issue 966](https://github.com/ianwijma/virtual-assistant/issues/966)).
- Eddy still takes `0.0.10` for older than `0.0.9`. The update inside the
  app does not have this fault.

## Open questions

- How does a household computer update itself? It has no launcher.
  Reading: not in this version. It does not look for updates, and an
  admin installs the new package by hand.
- What does Enter in the search line do on the update screen?
  Reading: it is the button "Upgrade". While the home server is older it
  does nothing, so that "Upgrade anyway" is always pressed on purpose.
