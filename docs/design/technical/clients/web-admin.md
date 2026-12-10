# Admin panel

The web application that configures the whole system. Part of
[the clients design](README.md).

Status: draft.

## What it is

A full single-page web application, served by the server. Everything the
server and the system do can be configured here. It is the place that
fulfils "a screen for every setting".

## What it holds

- People, roles and devices.
- Assistants: their identity, brain and abilities.
- The AI providers and the speech providers.
- A page for each feature of the system, including the
  [feedback](../server/feedback.md) reports.
- Which [modules](../modules/README.md) each assistant has.
- Each person's notification routing, which an admin can view and change.
- The log of summoning decisions, with the reason for each.
- The timeline of each request. See [the request timeline](#the-request-timeline).
- The log of admin access to other people's data.
- The audit log of settings changes. See [the audit log](#the-audit-log).
- The household device invites, and the devices waiting for approval.
- The wallpaper galleries. See [wallpapers](../server/wallpapers.md).
- The installing of, and signing in to, a vendor's AI command-line tool.
- The [vault](../server/vault.md): the names of the stored secrets, and
  setting, replacing or removing a secret. A stored secret is never
  shown back.

The feature pages land in two steps (decision 1202): routing, feedback,
timers and lists in milestone 2; wallpapers, the backup overview, email
and clipboard in milestone 3, once their backends are merged.

## What it keeps in the browser

The admin panel keeps no household data and no system setting in the
browser. Its Rust layer holds the protocol, the message interface and the
state of the screen, and every visit loads from the server.

- **The browser keeps only preferences of the page itself,** such as the
  accent colour and light or dark. It may also keep the profile photo of
  the signed-in person.
- **Session-related things may be kept in temporary storage** (decision
  748, widened). The core in the browser has temporary storage that lives
  as long as the tab's session, the browser's session storage. The page
  holds it for the core, which runs in a worker, and hands it to the core
  through the storage port. It holds session-related things only: the
  panel's credential, and where the page was, for example the step of the
  first set-up. The server keeps nothing extra for this: no cookie and no
  set-up progress.
- **No household data and no setting of the system is stored in the
  browser.**

### Signing in and out

- **A sign-in lasts until sign-out.** The credential does not expire on
  the server. It ends at sign-out or when the device is removed. In the
  browser it lives in the tab's temporary storage, so closing the tab also
  loses it.
- **The web admin always says desktop at sign-in,** so it is never picked
  as a person's phone. See [phone and tablet app](mobile.md#personal-use).
- **The sign-in screen of a returning admin** is a "Sign in" card with the
  email field, then the mail code, built from the set-up's own email and
  code card without the step dots. Every member can sign in to the panel
  and manages their own settings and their own things there. The pages
  for a member's own things are not built yet, so until they are, the
  panel tells a person who is not an admin "Only an admin can sign in to
  the admin panel." and removes the browser's device again. This is a
  stand-in that goes before the first release (decisions 1090 and 1091).
  The package "Admin pages: a member's own things" (Stage 4) builds the
  member's pages and removes the stand-in (decision 1092). A member who
  is not an admin uses the same admin pages. What they have no access to
  is left out: pages, list entries, fields and actions. There is no
  separate design for a member's pages (decision 1093). The pages are
  filtered to the member's own things: the devices list, for example,
  shows only their own devices. The leaving-out is done by the server
  only: it sends a member only what they may see, and the panel holds no
  access table of its own. The panel hides only the actions that the
  server would refuse. A member creates only their own assistants and
  their own settings, and no cap is set on their own assistants; they do
  not create people, household devices, invites, galleries or household
  assistants. A member may delete their own assistants and remove their
  own devices, and not themselves, other people or household things. A
  member does not see or restore removed things of their own; restoring
  is for an admin only. The panel does not offer a member a code for a
  new device; that comes only from the client apps. A member may turn on
  any module for their own assistant. The backup overview is hidden from
  a member. The settings search finds only the settings that the member
  can reach. The role comes from the server when the session starts. The
  panel may know the role and shapes what it shows from it, while the
  server stays the judge: an action that a person may not do is refused
  by the server and shown as an error. The purpose is that a
  member can set up their own things when needed, for example create
  their own assistant, also a second one. The client apps have no such
  pages, because their settings are for the device only and a person's
  own settings live in the admin panel at first (decisions 69, 1094 and
  1095).
- **Each signed-in browser is a personal device** in the devices list,
  named after the browser, so it can be removed.
- **A sign-out in the panel** clears the stored sign-in and removes that
  browser's device. Its place is a plain "Sign out" button with an icon
  at the foot of the side bar, bottom left (decision 1089).
- **How the page tells its core.** The UI tells its core where the page is
  with `session.page_location { location }`, and clears the sign-in with
  `session.forget_sign_in`. Both stay between the page and its core and
  never go to the server.
- **After a reload during the first set-up,** the server sends
  `setup.needed` to the returning admin while the default household
  assistant does not exist yet, so the page can return to its step.
- **The People page** loads the people from the server with `people.list`
  and `people.listed`.

## Who uses it

- **Every member can sign in** and manage their own settings and their
  own things.
- **An admin** manages their own, and also the household and the server.
- **At first it is the one place for a person's settings.** The phone
  app and the desktop client have a quick link that opens the admin panel
  already signed in, using the app's own sign-in, so nobody signs in
  twice. Settings that belong to one device, such as its keyboard
  shortcuts, stay on that device.

A person signs in with their email address and a one-time code sent to
it. The admin panel also holds the settings of devices that have no
settings screen of their own, such as whether a tablet in kiosk mode
listens for a wake word. See [household tablet](household-tablet.md).

## Layout and settings

The layout follows the width of the screen, like every client. See
[the clients](README.md). On a wide screen it has three columns: a side
bar of destinations with a search field, a plain list of what the chosen
destination holds, and the page of the chosen item. A destination with no
list of items, such as Speech or Feedback, has two. On a narrower screen
fewer columns are in view, and at the width of a phone the destinations
are a plain list under the search field.

- **Settings can be searched.** The search field finds any setting by its
  name and leads to it. See [settings](../server/settings.md).
- **Little is shown at once.** A page shows the high-level things first,
  and detail is one step further in. Every setting can be reached.
- **Settings pages are made by hand,** so that they belong together. A page
  generated from a feature's description is allowed where making one by
  hand is not worth it. See [A2UI](../a2ui.md).
- **Changes are saved with the Save bar,** as in every client.
- **It shows the accent of the person signed in,** and the household's
  before anyone is signed in. It uses the compact density.
- **Choosing an accent shows a preview.** The household's accent is
  previewed on the phone app, the tablet, the desktop and the admin panel.
  The accent of one device is previewed on that device only. The panel
  draws the preview itself, and nothing is sent to the real devices. See
  [protocol](../server/protocol.md).

### Pages

- **A person's page** holds their name, photo, email address, role,
  accent, devices and assistants. Inviting a person asks for an email
  address and a role. An admin may change everything on another person's
  page.
- **A device's page** holds its name, room and kind, vibration on a phone,
  the size of the chat's text, and what it is signed in as. For a
  household tablet it also holds the settings in
  [household tablet](household-tablet.md).
- **The Speech page** holds the provider, language and voice, the
  sensitivity of the wake word, and a button to test each. See
  [speech to text](../voice/speech-to-text.md) and
  [text to speech](../voice/text-to-speech.md).
- **The AI providers page** states two risks where a Claude subscription
  is signed in: a subscription is meant for ordinary, individual use, so
  shared household use can put the account at risk; and Anthropic's terms
  do not allow another application to offer the sign-in of a Claude plan
  or to send requests through it. See
  [AI providers](../server/ai-providers.md#where-a-subscription-runs).
- **A gallery's page** holds its pictures, which devices it is assigned to,
  and how often the pictures change: every 5 minutes at first, set per
  gallery from one minute to a day. See
  [wallpapers](../server/wallpapers.md).

## The request timeline

Only admins can open the request timeline, since it shows the first words
a person said.

- **The list of requests** shows a small strip in each row, made of the
  steps of that request, so that a slow request stands out.
- **The page of one request** shows each step as a bar, placed where it fell
  in time. Each step is recorded with its start and its end, so that steps
  that run at the same time overlap.
- **A screen that an assistant composed** is recorded in it. See
  [A2UI](../a2ui.md).

## The audit log

Every change of a setting is in the audit log, filtered by person, by kind
of change and by date. Each entry is classified as one that can be undone
or not, and carries the reason when it cannot.

- **Undo is offered** for a changed setting, an accent, pinned areas and a
  renamed thing, also when it has been changed again since. It sets the
  field back to the value it had before that change, as the log holds it.
- **Undo is not offered** for removing a person or a device, for an
  approval, for anything that was sent, or for deleted data. The entry
  says why.

## First-run setup

A new server is set up here. Opening the server's address in a browser
starts the setup. It creates the first admin, names the household, and
sets the mail account for sign-in codes, the AI provider and speech.

The setup opens with a welcome, in which the figure of the default
household assistant says "Hello": the real butterfly figure, playing its
wave in a loop, on a canvas that holds only the butterfly. The welcome
may grow taller for it. It is done after the figure package (S7),
tracked in [issue #76](https://github.com/ianwijma/virtual-assistant/issues/76);
until then it shows a placeholder. See [the visual design](../../visual/admin-panel.md). Around it the greeting is shown in a
fixed handful of languages, for show, whatever languages the setup itself
is offered in. The language is chosen on the welcome; it offers English
only until translations exist. On the first-run
setup it sets the household's language: the start for the interface on
every device, and the language of the default assistant. On a later
device's setup it sets that device's interface language only. Each step is then
one pane, with the steps shown on top. The first-run set-up has six
steps, each its own pane: the welcome, the mail account, the first
admin's code, the household, the AI provider and speech. The same panes set up every new
phone, tablet or desktop that joins the household, in five short steps: a
welcome, finding the home server, personal or household, signing in with
an email address and a code or an invite code, and a last pane for its
name, its room and the microphone. See [pairing](../server/pairing.md).

The mail account is set first. The first admin then confirms their email
address with a code sent to it, like everyone else, which also proves the
mail account works.

The set-up talks to the server over the one connection, with `setup.*`
messages. They are listed in
[protocol](../server/protocol.md#the-set-up-messages).

- While the server has no admin, it sends `setup.needed` after the
  welcome, and the page shows the set-up.
- The set-up sends `setup.mail_account` and `setup.household`. The server
  answers each with `setup.saved` or `setup.refused`. `setup.household`
  carries the household's name and the language chosen on the welcome;
  the server keeps the language as the household's interface language.
  Until the household is named, the server calls it "Heem".
- The AI provider pane sends `setup.ai_provider`. Its save makes the
  default household assistant on the server. See
  [assistants](../voice/assistants.md). The message is added to the
  protocol in a small pull request of its own. The pane lists all four
  providers, in the order Claude Code, Codex, OpenRouter, Ollama, and
  chooses OpenRouter by default until the others run. The server refuses a
  provider it cannot run, and the pane shows "Choose OpenRouter". The "API
  key" field is shown only for a provider that needs a key, which today
  is OpenRouter. For the others the field is hidden and no key is sent.
- The mail account uses encryption by default. Its settings have a
  switch with which an admin turns encryption off, for any mail server,
  not only one on the same machine.
- The first admin is the first person who confirms an emailed code with
  the ordinary sign-in messages while the server has no admin. After
  that only an admin may send the `setup.*` messages.

Set-up starts small: a small local speech model and a small local voice,
downloaded during set-up, so the system runs on modest hardware. It
then suggests better options, local or cloud, and the cloud ones can be configured
there and then.

## How it is built

A TypeScript front end, drawn with the shared component library, written
in React, and served by the server. It has the Rust data layer in the
browser, compiled to WebAssembly, so that every client and the admin
panel share the same Rust data layer. In the apps the layer lives inside
Tauri. In the admin panel it lives in the page and speaks the shared
message interface to the server over a WebSocket. The server checks each
message against what the signed-in person and the device may do. A
person who is not an admin can open it and sees their own part. See
[protocol](../server/protocol.md).

The browser build of the core is therefore part of the first release,
and the admin panel is where it is proved to build and run. What a page
can and cannot do is in [the Rust core in a
browser](../../../reference/core-in-the-browser.md).

Browsers need HTTPS. See [networking](../server/networking.md).

- **A shipped server finds the panel's build in a folder `admin` next to
  the server program,** as the release puts `espeak-ng-data` next to it,
  when it is started without `--admin-dir`. The release archive holds the
  panel's build as `admin/`. Without that folder the server serves its
  test page, which is for tests only.

## The admin backend

- **All the admin messages are in one protocol file,** `admin.rs`, with
  their dotted names by area (`assistants.*`, `devices.*`, `modules.*`
  and so on). That includes `setup.speech`, `signin.link` and the
  `signin.code_*` messages. The protocol files of the set-up and the
  sign-in are not changed.
- **The handlers may add small functions to the modules they need**
  (assistants, identity, pairing, vault, the settings keys in
  `crates/core`, the modules gateway, providers). Each addition is made
  in the pull request that needs it, and the wiring lines (`lib.rs`,
  bootstrap) are in the wiring pull request. The handlers write no SQL
  against another module's tables.
- **The quick link is used once and is valid for 2 minutes.** Redeeming
  it acts like an accepted code, and then the browser registers as a
  personal device, as on a normal sign-in. The address in the link is
  the server's own address that the device connected to.
- **The provider list holds the supported providers,** OpenRouter and
  Ollama. A provider's state is `not_set_up` (it needs a key and none is
  in the vault), `ready` (a key is stored, or none is needed) or
  `failing` (the last test failed, kept in memory). A test is a
  one-token chat call to the chosen model.
- **An admin sets a device's name and room, not its kind.** The kind
  stays fixed, and the device page only shows it.

## Open questions

Admin pages: a member's own things.

- Where do the member's fake fixtures live? a) In
  `pages/member/fakeMember.ts`, plugged into `setup/fakeServer.ts` by the
  wiring pull request. b) In `setup/fakeServer.ts`, by the owner of that
  package.
  Owner's feedback: stop building this feature for now. The back end must
  be in place first, before the front end; the owner does not want mock
  data everywhere. The plan is to be revisited.
  Status on 2026-12-11: the package is now built against the real server,
  so this may no longer be needed.
- Where does a member land after sign-in? (needs preview) a) Their own
  person page. b) Their Assistants list. c) Their Devices list.
  Suggested answer: a). An admin lands on People; the member's equivalent
  is their own entry.
- The People destination for a member (needs preview): a) hidden; the
  member reaches their own page from a "Profile" entry or the side bar
  foot. b) Shown, listing only themselves. c) Shown read-only with the
  whole household.
- The role field on a member's own page (needs preview): a) shown
  read-only, or b) hidden?
  Suggested answer: a). The person page holds the role; only changing it
  is forbidden.
- Household devices in a member's Devices list (needs preview): a)
  hidden, or b) shown read-only, in their own group?
  Suggested answer: a). The decided example says "only their own
  devices".
- Household assistants for a member (needs preview): rule 1000 lets a
  member change household things, while the roles table says the admin
  manages assistants. a) Hidden. b) Shown read-only. c) Shown and
  changeable, as rule 1000 reads.
- Guest setting on a member's own assistant (needs preview): a) left out,
  since an own assistant is never a guest, or b) shown?
  Suggested answer: a), once the reading that an own assistant is never a
  guest is confirmed.
- AI providers, Speech and the AI command-line tool pages for a member
  (needs preview): a) hidden, b) shown read-only, or c) the member may
  connect their own provider account for own assistants.
  Suggested answer: a). Household and server settings are the admin's.
- Feedback for a member (needs preview): a) hidden, b) shown with only
  their own reports, or c) shown with send-to-GitHub left out?
- Logs for a member: summoning log, admin access log, audit log (needs
  preview). a) All hidden. b) Each filtered to the member's own entries,
  with undo on own changes. c) Admin access log only, filtered to their
  data.
- Wallpaper galleries for a member (needs preview): a) hidden, b)
  read-only, or c) read-only, and the member may add pictures?
- Reading: the package "Admin pages: a member's own things" is paused
  until the server side for a member (the role with the session, and the
  server leaving out what a member may not see) is built, and the
  implementation plan is revisited for building the back end before the
  front end instead of against mock data. Whether this holds for other
  admin pages packages too is not said.
  Status on 2026-12-11: Admin backend and Admin panel on the real server
  are merged.
- Needs and start condition of the package. Decision 1345 says the
  package is built after the four packages "Admin pages: people and
  devices", "Admin pages: assistants, AI and speech", "Admin pages: logs"
  and "Admin pages: features" have merged. The package text on develop
  (changed in pull request 178) lists only Admin backend and Admin panel
  on the real server, and nothing on develop records a change to decision
  1345. a) Keep decision 1345: add people and devices, assistants/AI/speech
  and features to Needs, and logs only if a member sees logs. b)
  Develop's text: start now and build only what has a page. c) Split: a
  first pull request now (role source, routing, refusal removed,
  destinations by role), and the pages part after people and devices and
  assistants/AI/speech have merged.
  Suggested answer: c), which keeps the intent of decision 1345 and
  unblocks the routing.
- Where does the role come from at session start (decision 1354)? a)
  `role` is added to `session.welcome`, in a small protocol pull request
  first. b) The panel asks `people.get` for `welcome.person` right after
  the welcome, with no protocol change.
  Suggested answer: a). It is the literal reading of decision 1354, and
  the client apps can use it too.
- The server still sends a member their revoked devices, against
  decisions 1346 and 1349. a) This thread makes a small pull request to
  `apps/server/src/admin`, Admin backend's folder, as Admin logs backend
  does for its calls. b) A GitHub issue for a later backend fix, and the
  panel hides them meanwhile. c) The panel hides them for good.
  Suggested answer: a). Decision 1349 puts the leaving-out on the server.
- A member's own settings page (the person scope of settings): no package
  owns it in the panel. a) Admin pages: people and devices, on the
  person's page. b) This package, in `pages/member`. c) Later, outside
  this package. No suggested answer yet.
