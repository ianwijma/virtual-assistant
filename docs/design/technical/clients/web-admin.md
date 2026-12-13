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
  shown back. "Vault" is a side-bar destination after Speech, with a key
  icon, and has two columns, with no list column. Its page lists the
  stored names in one inset list, each with "Replace" and "Remove", and
  "Add a secret" below. A name is shown as stored, for example
  `openrouter_api_key`; friendly labels for known names can come later.
  "Remove" asks first, in a sheet "Remove <name>?" that says "Anything
  that uses this secret stops working until it is set again.", with
  Cancel and Remove. "Add a secret" with a name that is already stored
  replaces the value without a warning, as the server's `vault.set` does.

The feature pages land in two steps (decision 1202): routing, feedback,
timers and lists in milestone 2; wallpapers, the backup overview, email
and clipboard in milestone 3, once their backends are merged.

- **The wallpaper, backup, email and clipboard page code stays in pull
  request 168 on the typed fake and is not wired into the frame.** "Admin
  pages: features of milestone 3" wires those pages to the real messages
  (decision 1458).
- **The timers and lists pages finish read-only in "Admin pages:
  features".** The real server has only the admin reads
  `timers.household_read` and `lists.household_read`. Admin writes for
  them, if any, come with the design of those pages. "Save a change" with
  the save bar holds for the routing and feedback pages (decision 1459).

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
  and manages their own settings and their own things there. The
  member's own pages (profile, own settings, own devices and own
  assistants) are built, and the panel does not refuse a person who is
  not an admin (decisions 1091 and 1092). A member sees no feature pages
  (decision 1539). A member who
  is not an admin uses the same admin pages. What they have no access to
  is left out: pages, list entries, fields and actions. There is no
  separate design for a member's pages (decision 1093). The pages are
  filtered to the member's own things: the devices list, for example,
  shows only their own personal devices, and the household's devices
  are hidden from a member. The guest setting is left out on a member's
  own assistant, since an own assistant is never a guest assistant. The
  leaving-out is done by the server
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
  a member. A member lands on their own person page (their profile) after
  sign-in. The People destination is hidden from a member; a "Profile"
  entry in the side bar leads to their own page. The pages AI providers,
  Speech and the AI command-line tool, the Feedback page and all logs
  (the summoning log, the admin access log and the audit log) are hidden
  from a member, and the server refuses a member's request for any of
  them. A member sees only their own assistants: the household's
  assistants are hidden from a member, and the server refuses a member's
  request for them. A member sees the wallpaper galleries read-only and
  may add pictures and remove a picture they added themselves, only
  their own. The server checks in the handler who added the picture and
  refuses a member's change or removal of a gallery or of another
  person's picture; the page shows the remove action only on a member's
  own pictures. A member's own assistant gets its AI provider and model
  from the household's assistant: the server copies them when the member
  creates it and keeps them when the member changes it; only an admin
  changes them, and the panel leaves those fields out for a member. A
  member sees no feature pages (Timers, Lists, Notifications) for now: the
  panel leaves them out and the server refuses them. This may be widened
  in a later package. The server leaves the voice assignment snapshot
  (the household assistant's id, name and wake phrases) out for
  admin-panel sessions, so a member's panel never receives it; voice
  devices keep it (decision 1541). The settings search finds only the settings that the member
  can reach. The role comes from the server when the session starts, as
  a `role` in the session welcome message (`session.welcome`), added in a
  small protocol and server pull request that is merged first. The
  server leaves the devices a member has removed out of what it sends
  them (decisions 1352 and 1355), fixed in a small pull request in
  Admin backend's folder. The
  panel may know the role and shapes what it shows from it, while the
  server stays the judge: an action that a person may not do is refused
  by the server and shown as an error. A member's own settings page (the
  person scope of settings) is built by the package of a member's own
  things, in `apps/web-admin/src/pages/member`. The package is built in
  two parts. The first part is the role, the routing of a member into
  the panel, the removal of the refusal above, and showing a member only
  the destinations they may reach. The second part is the member's own
  devices, profile and assistants, built after "Admin pages: people and
  devices" and "Admin pages: assistants, AI and speech" have merged
  (the features page only as far as a member sees it). The
  panel is built against the real server: there is no mock data for a
  member, and tests sign in as a member on a test server. The role field
  on a member's own profile page is shown read-only; only changing it is
  forbidden. A job in CI checks that a member signs in on a real server:
  an end-to-end job that builds the server and the panel and drives the
  panel in a browser, added before part 1 merges. The purpose is that a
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
list of items, such as Speech, Feedback or AI providers, has two. On a narrower screen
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
- **The household's accent is chosen in the admin panel, and a device's
  accent in that device's own settings,** in stage 5 (decision 1591).
  Read as one package, "Accents of the household and a device", that
  builds both: the household's Accent page in the admin panel, and an
  Accent page in the settings of the desktop app and the phone app
  (a reading, to confirm).

### Pages

- **A person's page** holds their name, photo, email address, role,
  accent, devices and assistants. Inviting a person asks for an email
  address and a role. An admin may change everything on another person's
  page.
- **A device's page** holds its name, room and kind, vibration on a phone,
  the size of the chat's text, and what it is signed in as. For a
  household tablet it also holds the settings in
  [household tablet](household-tablet.md).
- **The voice and the model of an assistant are chosen with one
  selector,** a core component of the
  catalog: a compact button that shows the provider and the chosen name,
  and a popup (a sheet on a phone) with the providers, a search box and a
  list whose rows are chosen with a click; a voice can be played as a
  preview without choosing it. It replaces the Voice select and the Model
  text field on the assistant's page and the voice select on the Speech
  page. It is designed and approved by the owner before it is built. The
  earlier assistant is a reference only; its code is not ported. Its
  design is in [the visual design](../../visual/admin-panel.md).
- **The messages that list the voices (with provider, language and
  whether installed) and the models of an AI provider** are added by the
  thread of the admin pages for assistants, AI and speech, in a small
  protocol and server pull request of its own, merged before the selector
  is used in the pages.
- **Favourites of the selector are each person's own.** An admin's stars
  show only for that admin.
- **The voice catalogue and the download of a voice are built by the
  package "Speech engines in the server".** The catalogue starts with the
  Piper voice ljspeech and the Kokoro voices. Until that package is
  merged, the selector shows the voices the server reports, which is an
  empty list on a real server, and the download control stays hidden. Nothing
  is added to the server's voice list in the meantime, so an assistant's
  voice cannot be changed on a real server until that package is merged.
  The pull requests of the package "Admin pages: assistants, AI and speech"
  go to the owner's review with the voice clause of their "Done when" shown
  by the pages' test only; the clause is proven against the real server
  after the package "Speech engines in the server". See
  [text to speech](../voice/text-to-speech.md).
- **The model list of the selector shows every model the provider
  reports.** "Use a model by name" takes any model.
- **After a provider change the model is not chosen.** When an admin
  changes an assistant's provider, the selector shows "Choose a model"
  and Save waits until the admin picks one of the new provider's models.
  See [AI providers](../server/ai-providers.md).
- **The Speech page** holds the provider of each side, language and voice
  (chosen with that selector), the sensitivity of the wake word, and a
  button to test each. The page saves speech to text in
  `speech_to_text_provider` and text to speech in
  `text_to_speech_provider` (the provider of the chosen voice); the voice
  no longer implies the provider. It does not hold the interruption
  numbers for now; they keep their defaults. See
  [speech to text](../voice/speech-to-text.md) and
  [text to speech](../voice/text-to-speech.md).
- **The AI providers page has no list column,** like Speech and Feedback;
  its page takes the room of the second column.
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
- **The pages of the features** (routing, feedback, wallpapers, backups,
  timers, lists, email and clipboard) are in
  `apps/web-admin/src/pages/features`. Until the protocol has the
  messages of a feature, its page runs on a typed in-memory fake
  (`FeaturesInterface`). The thread that adds the protocol file of a
  feature replaces the fake of its page with the real messages.
- **The feedback reports with the issue preview, the wallpaper
  galleries and the list of backup copies stay on the admin feature
  pages.** They are admin work.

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
- **Clicking a row of the Requests log opens the page of that request,**
  with its bars. It is part of "Admin pages: logs".
- **The Audit log has no "Kind of thing" filter chip** until the backend
  can filter by kind. All four logs filter by person, device and time.
  The time filter offers Any time, Today, Last 7 days, Last 30 days and a
  custom range. The four logs sit flat in the side bar after Vault. See
  [the admin panel](../../visual/admin-panel.md).
- **A request row shows the device name** where the mockup shows the
  request's first words, because the stored timeline holds no words.
- **A timeline step is a point in time.** A step's bar length is the time
  until the next step, and the last step has no length.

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

## The access log

Every admin read or change of another person's data is in the access log.

- **These admin actions write an entry:** every read or change of another
  person's person record, devices, settings, assistants and photo (the
  people, devices, settings, assistants and photo handlers). Household
  things and the admin's own things are not logged. A listing that shows
  several people's things (devices, removed people, assistants) writes
  one entry per other person shown, with the listing's message as
  `request_type`. `people.list` and `devices.revoke` are handled in the
  connection dispatch (`apps/server/src/connection/session.rs`), outside
  the admin handlers, and are not yet logged.
- **The person filter matches both sides** in the access log: the admin
  who acted and the person whose things were read. In the settings audit
  log it matches who made the change, not whose setting it is. An owner
  filter can follow.
- **Entries are kept with no deletion for now,** in the access log and
  the settings audit log, like the summoning log. Their retention is
  decided together with the summoning log's, see the open question
  below.

## How a log is read

- **Every log read returns at most 200 entries, newest first.** This holds
  for the request timelines, the summoning decisions, the settings audit
  log and the access log.
- **The next page is asked with `before`.** The request can carry an
  optional `before` position: the time and the entry id (as tie-break) of
  the last entry of the previous page. The reply says whether older
  entries exist.
- **Older entries load on scroll.** When the admin reaches the end of a
  log's list and the reply says older entries exist, the page asks the
  next 200 with `before` and adds them below. A small line "Loading older
  entries…" shows at the end while they load. This holds for all four
  logs.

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

The speech step of the set-up has no pickers: it shows one fixed line,
Moonshine and the Piper voice `ljspeech`. On Continue it sends
`setup.speech` with provider `moonshine` (decision 722; the speech-to-text
provider is saved in `speech_to_text_provider`, see
[settings](../server/settings.md)),
voice `ljspeech` (decision 722), and the language chosen on the welcome
step.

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
  stays fixed, and the device page only shows it, read-only.
- **An assistant's page assigns it in a group "Assigned to",** in place of
  a "Scope" group. A "Belongs to" select holds Household or one person,
  shown by email address, and a "Devices" choice has the labels "All" and
  "Chosen", with a toggle for each device when Chosen is picked. It is
  saved with the Save bar, like the other fields. See
  [the visual design](../../visual/admin-panel.md).
- **The admin panel shows a code where the admin generates it,** so the
  admin can hand it to a person or type it on a device. Once the code is
  used it is never shown again (decision 1516). The people and devices
  package proves `signin.code_for_device` in its end-to-end test only, and
  builds no screen for it. Whether a client app shows a code from a
  signed-in device is left to the client packages (reading, see the open
  questions).

- **The admin's read of timers and lists** uses messages in the protocol
  files `timers.rs` and `lists.rs`, handled in `apps/server/src/admin`.
  They are request and reply, not sync, since the admin panel keeps no
  household data.
- **The admin read includes other people's private reminders and private
  lists,** since an admin can read all data for now.
- **Each admin read of timers and lists that returns another person's
  private reminders or private lists writes one access-log entry for
  each such person,** with the read message as `request_type`, like the
  other admin listings (see [the access log](#the-access-log)). The
  admin's own and the household's things are not logged.

## Open questions

- How long are the rows of the summoning log, the access-log entries and
  the settings audit entries kept? Nothing is deleted now. See the
  summoning-log retention question in
  [summoning](../voice/summoning.md).
- Where do the interruption numbers that
  [settings](../server/settings.md) says only an admin changes (2000 ms,
  500 ms and 4000 ms) go later, and how do they relate to the silence
  timings of each assistant (250 ms and 600 ms, set per assistant, see
  [assistants](../voice/assistants.md#settings-of-an-assistant))? They are
  not on the Speech page for now.

- Reading: a feature page in the admin panel is mainly for configuration
  and for admin tasks, such as creating and managing wallpaper galleries.
  Content that belongs to people is not managed there; that happens
  through the clients. A feature page may show such content read-only, so
  an admin can see what people are doing.
  Feedback (owner, 2026-12-12): "I think a feature page is not needed to
  be read by the end user. By a normal member."
  Reading: feature pages are for admins only. A normal member does not
  need to read them, so a member sees no feature pages (decision 1539).
  Whether an admin's feature page shows people's content read-only is
  still to confirm.
- What does the read-only view of people's content on a feature page
  leave out? The owner's example: a birthday gift list that the admin
  should not see. It belongs to the design of the timers, lists, email
  and clipboard pages. See also [lists](../server/lists.md#open-questions).
- The Timers admin page is not designed. A page built on this reading
  stays in pull request #168 as a read-only placeholder (decision 1459):
  household alarms and running timers are shown, nothing is written.
  Changing alarms waits for the approved design.
  Feedback (owner, 2026-12-09): design it before implementing, using
  existing components and existing views as examples. The page is
  reworked after the design is approved. This is design work for a design
  thread the owner starts.

Admin pages: people and devices.

- Reading: the admin panel has no screen for a code from a signed-in
  device; the owner describes only codes an admin generates. Whether a
  client app shows a code from a signed-in device is a question for the
  client packages. The people and devices package proves
  `signin.code_for_device` in its end-to-end test only.
  Feedback (owner, 2026-12-12): "A code is single use only. So once
  signed in, it's not needed anymore. So we don't need to show it
  anywhere"
  Feedback (owner, 2026-12-12): "We only show the code to ones still
  active to be claimed, so we don't show it after it's claimed"
  Feedback (owner, 2026-12-12): "in the admin panel, you are able to
  generate a device code, right? Then it's visible on the generator
  because I don't know how else you hand it out, right? Then you give it
  to a device or to a person for their device. They register their
  device, the code is used, and then it's never shown again because it
  is used."

Accents.

- Reading: the owner's choice "Admin panel + device" (decision 1591)
  means one new package, "Accents of the household and a device", in
  stage 5, that builds both halves: the household's Accent page in the
  admin panel, and an Accent page in the settings of the desktop app and
  the phone app. Both use the accent picker and the `accent_name` the
  server already keeps for the household and a device (decision 1250).
- The household tablet is a household device and runs the Android build
  of the app. Which package builds its reset, which is for an admin, and
  the choice of its own accent? "Reset and sign out on the clients" and
  "Accents of the household and a device" name the desktop app and the
  phone app only. See also [settings](../server/settings.md).
  Suggested answer: those two packages cover the household tablet too,
  and then also need Household tablet; on the tablet both are for an
  admin, as [settings](../server/settings.md#reset) says for a reset.

