# Admin panel

The web application that configures the whole system. Part of
[the clients design](README.md).

Status: draft.

## What it is

A full single-page web application, served by the server. Everything the
server and the system do can be configured here. It is the place that
fulfils "a screen for every setting".

It has a link that opens the [web app](web-voice.md) at `/app` on the same
server (decision 2550). It is called "Open web app" (decision 2588) and is in
the menu (decision 2612): a button at its foot, as decision 2612 is read. It
opens a new tab that gets nothing of what the panel stored.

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
  shown back. "Vault" is a side-bar destination after Listening, with a key
  icon, and has two columns, with no list column. Its page lists the
  stored names in one inset list, each with "Replace" and "Remove", and
  "Add a secret" below. A name is shown as stored, for example
  `openrouter_api_key`; friendly labels for known names can come later.
  "Remove" asks first, in a sheet "Remove <name>?" that says "Anything
  that uses this secret stops working until it is set again.", with
  Cancel and Remove. "Add a secret" with a name that is already stored
  replaces the value without a warning, as the server's `vault.set` does.
  An admin's GitHub token has only "Replace": its owner removes it on the
  [Feedback](../server/feedback.md) page (decision 2219).

The feature pages land in two steps (decision 1202): routing, feedback,
timers and lists in milestone 2; wallpapers, the backup overview, email
and clipboard in milestone 3, once their backends are merged.

- **The wallpaper, backup, email and clipboard pages come with "Admin
  pages: features of milestone 3",** on the real messages (decision
  1458). How they look is in
  [the visual design](../../visual/admin-panel.md).
- **The timers and lists pages finish read-only in "Admin pages:
  features".** The real server has only the admin reads
  `timers.household_read` and `lists.household_read`. On both pages an
  admin only looks. "Save a change" with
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
- **What a person typed and has not saved is kept in the same temporary
  storage,** because a phone may throw a page away while another app is in
  front. It is cleared when it is saved or dropped, when the set-up is
  done, and at sign-out. The set-up, the sign-in and every page with
  something to edit do this.
- **Passwords and keys are never kept.** After the browser loaded the page
  again a form asks for them again, with a line such as "Type the password
  again." or "Enter the API key again." under the field. The value of a
  secret in the vault and a pasted sign-in code count as keys. The address
  of a server is not kept either when it has a user part or a query, or
  something else than a port after the host: it may hold a password.
- **New wallpaper pictures cannot be kept,** as they are files. The page
  asks to add them again. The other edits of a gallery come back.
- **Of a feedback report only which facts and log lines were removed is
  kept,** never its words. An edit of its title or words that is not saved
  is gone after a reload.
- **Nothing else of the household's data and no setting of the system is
  stored in the browser.**

### A lost connection

A phone drops the connection while another app is in front. That never
costs what was typed.

- **The connection comes back by itself, without loading the page
  again,** also before a sign-in. When the page is seen again, or the
  device is back online, it is tried at once. The page then also asks the
  server for a sign of life, since a phone may close a connection without
  a word.
- **"Home cannot be reached" is said after 20 seconds.** Until then the
  page stays as it is. What is asked of the server waits up to five
  seconds, until the next try to connect has failed at the latest: then it
  is reported as failed and never sent later. After the 20 seconds the
  panel is hidden, with all that was typed still in it.
- **The page is loaded again only** when the welcome is for someone else,
  or when the server was updated and nothing is being typed.
- **A page nobody types in is read again** when its reads were cut off, or
  after more than a minute without a connection.

### Signing in and out

- **A sign-in lasts until sign-out.** The credential does not expire on
  the server. It ends at sign-out or when the device is removed. In the
  browser it lives in the tab's temporary storage, so closing the tab also
  loses it.
- **A browser stays the same device** (decisions 2833 and 2861). It makes a random key
  once and keeps it in its lasting storage. It sends the key when it signs in,
  and the server keeps only the hash, with the person and the device. The
  next sign-in of that person in that browser gets the same device, with a
  fresh credential, and the earlier credential stops working. So only the
  newest tab stays signed in. The key is no sign-in: it counts only after a
  code, a link or Google was accepted for the same person, so who steals it
  gets nothing with it. Another person in the same browser gets a device of
  their own. A browser that cleared its storage is a new device. The web app
  uses the same key. See
  [a browser is known again](../server/pairing.md#a-browser-is-known-again).
- **The admin panels from before this are removed once,** at the update, as no
  browser can be matched to them (decision 2862). Everyone signs in to the
  panel once more.
- **Signing out keeps the device** in the list, without a sign-in. Removing it
  in the list takes it away.
- **Below the devices is the folded list "Not signed in"** with what is open
  without a sign-in. See
  [pairing](../server/pairing.md#what-is-not-signed-in).
- **The web admin says at sign-in that it is the admin panel,** so it is
  never picked as a person's phone or as a device that holds timers. See
  [phone and tablet app](mobile.md#personal-use) and
  [pairing](../server/pairing.md).
- **The list of devices names a browser for what it is** (decisions 2608 and
  2609): "Admin panel", with sliders as its icon, or "Personal web app" and
  "Household web app", with a browser window. The page of an admin panel in
  that list has the same settings as the page of a person's own computer
  (decision 2610).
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
  new device; only an admin makes one. A member may turn on
  any module for their own assistant. The backup overview is hidden from
  a member. A member lands on their own person page (their profile) after
  sign-in. The People destination is hidden from a member; a "Profile"
  entry in the side bar leads to their own page. The pages AI providers,
  Talking, Listening and the AI command-line tool, the Feedback page and all logs
  (the summoning log, the admin access log and the audit log) are hidden
  from a member, and the server refuses a member's request for any of
  them. A member sees only their own assistants: the household's
  assistants are hidden from a member, and the server refuses a member's
  request for them. A member sees the wallpaper galleries read-only and
  may add pictures where an admin allows it for that gallery, and remove
  a picture they added themselves, only their own. The server checks in the handler who added the picture and
  refuses a member's change or removal of a gallery or of another
  person's picture; the page shows the remove action only on a member's
  own pictures. A member's own assistant gets its AI provider and model
  from the household's assistant: the server copies them when the member
  creates it and keeps them when the member changes it; only an admin
  changes them, and the panel leaves those fields out for a member. A
  member sees no feature pages (Timers, Lists, Notifications) for now: the
  panel leaves them out and the server refuses them. This may be widened
  in a later package. The page of the [equipment](../server/equipment.md),
  once it is built, is an exception: every member may open it. The server leaves the voice assignment snapshot
  (the household assistant's id, name and wake phrases) out for
  admin-panel sessions, so a member's panel never receives it; voice
  devices keep it (decision 1541). The panel says what it is with
  `admin_panel` in its capabilities. It gets no figures and no state of a
  voice either. The settings search finds only the settings that the member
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
- **A sign-out in the panel** clears the stored sign-in and keeps that
  browser's device in the list, signed out. Its place is a plain "Sign out" button with an icon
  at the foot of the side bar, bottom left (decision 1089). Above it is
  "Report a bug or idea" (decision 2475). Only the list of destinations
  scrolls, so both stay in sight.
- **How the page tells its core.** The UI tells its core where the page is
  with `session.page_location { location }`, and clears the sign-in with
  `session.forget_sign_in`. Both stay between the page and its core and
  never go to the server.
- **Every view has an address of its own.** The page comes first, by its
  name in the side bar, then what is open on it: `/ai-tools`,
  `/people/<person id>`, `/devices/<device id>`, `/feedback/<report key>`,
  and `/assistants/new` for one that is being added. On a phone the list
  of pages is `/menu`. An address holds ids only, never a name or an email
  address.
- **A reload stays where it was, and the browser's Back and Forward
  work.**
- **Every way out asks first when something is not saved:** a press in the
  side bar or in a list, Back and Forward, and a link that opens in the same
  tab. An open sheet asks for itself, with the word of its own button. The
  address stays until the person has chosen. A reload and a closed tab get
  the browser's own question, as a password, a key or a secret would be lost.
- **Sign out and Switch ask too.** When a form is sent as the way out, the
  page is left only once the server took it. When it was refused, the page
  stays and says why.
- **The server answers only the panel's own addresses with the panel.** It
  knows them by their first part, and which pages have something that can be
  open on them. A file that is missing and any other address are not found.
- **An address may be opened before signing in.** The panel goes on to it
  after the sign-in. A page the person does not have, such as a member at
  `/vault`, leads to their own first page. A sign-out goes back to the
  server's own address.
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
list of items, such as Talking, Feedback or AI providers, has two. On a narrower screen
fewer columns are in view, and at the width of a phone the destinations
are a plain list under the search field.

- **Settings can be searched.** The search field finds any setting by its
  name and leads to it. See [settings](../server/settings.md).
- **Little is shown at once.** A page shows the high-level things first,
  and detail is one step further in. Every setting can be reached.
- **Settings pages are made by hand,** so that they belong together. A page
  generated from a feature's description is allowed where making one by
  hand is not worth it. See [A2UI](../a2ui.md).
- **Changes are saved with the Save bar,** as in every client. It floats at
  the bottom of the screen on every page, wherever the page is scrolled to.
  While the on-screen keyboard is open it sits right above the keyboard.
- **The panel is exactly as high as the part of the screen that is
  visible.** A phone's address bar, its own bar at the bottom and the
  on-screen keyboard do not cover it. Each column scrolls inside itself, so
  a long list or page never makes the panel taller.
- **On the Home Screen of an iPhone or iPad it opens without the bars of the
  browser,** on every page. Its web app manifest asks for it, as that of the
  [web app](web-voice.md#iphone-and-ipad) does, and it is an app of its own
  beside it, "Heem admin". This is still to be tried on an iPhone. The try
  includes "Open web app": `/app/` lies within the panel's scope, so iOS may
  open it inside the panel, with a set-up of its own there.
- **The page never zooms,** as in the
  [web app](web-voice.md#how-it-is-built) (decision 2825).
- **It shows the accent of the person signed in,** and the household's
  before anyone is signed in. It uses the compact density.
- **Choosing an accent shows a preview.** The household's accent is
  previewed on the phone app, the tablet, the desktop and the admin panel.
  The accent of one device is previewed on that device only. The panel
  draws the preview itself, and nothing is sent to the real devices. See
  [protocol](../server/protocol.md).
- **The household's accent is chosen in the admin panel, and a device's
  accent in that device's own settings,** in stage 5 (decision 1622).
  One package, "Accents of the household and a device", builds both
  (decision 1625):
  the household's page in the admin panel, called "Appearance", and a page
  "Accent" in the settings of the desktop app and the phone app (decision
  2103). It also builds the
  Accent page in the household tablet's own settings, for the tablet's
  own accent, which an admin chooses (decision 1626). The household's
  accent is chosen only in the admin panel.
- **On the household tablet an admin saves the accent with an emailed
  code.** The tablet sends the change together with the code of decision
  1825, and the server checks the code before it saves (decision 2100).
  This needs no new table. See
  [household tablet](household-tablet.md#areas-and-settings).

### Pages

- **The page "Help"** is for everyone, at `/help`. It lists questions about
  Heem with a search, and a button to the page an answer is about. It uses
  no AI: these are the texts the assistants answer from, see
  [help about Heem itself](../harness/tools.md#help-about-heem-itself).
- **The page "About you"** is for everyone, at `/about-you`, see
  [memory](../harness/memory.md#the-first-version-about-you).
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
  text field on the assistant's page and the voice select on the Talking
  page. It is designed and approved by the owner before it is built. The
  earlier assistant is a reference only; its code is not ported. Its
  design is in [the visual design](../../visual/admin-panel.md).
- **The assistant's page has a Figure select** to choose the assistant's
  figure. Without a choice, a new assistant gets the default butterfly.
  Under it stands a select for the figure's look: the axolotl's colour, the
  kind of bee or the butterfly's wing pattern. The figure on the page's
  card shows the choice at once, before it is saved.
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
- **The Talking page** holds the household's voice (chosen with that
  selector), its language and a test; the
  [cloned voices](../voice/voice-cloning.md); and, in the group "Cloud
  voices", the cloud voice companies with their keys, see
  [cloud voices](../voice/text-to-speech.md#cloud-voices). It saves text
  to speech in `text_to_speech_provider` (the provider of the chosen
  voice). See [text to speech](../voice/text-to-speech.md).
- **The Listening page** holds speech to text with its company, key and
  test, how long Heem waits when a person pauses, the sensitivity of the
  wake word with its test, and an advanced part. It saves speech to text
  in `speech_to_text_provider`. See
  [speech to text](../voice/speech-to-text.md).
- **ElevenLabs talks and listens with one key.** It is the same key in
  the vault, it can be given on either page, and both pages show it as set
  up.
- **Each of the two pages has its own save bar,** and its own unsaved
  changes.
- **How long Heem waits when a person pauses** stands in the open on the
  Listening page, as three choices: Short (0.4 seconds), Normal (0.6, the
  default) and Long (1.5). A line under it says that every answer comes
  that much later. A value that is none of the three is shown in words,
  with no choice marked.
- **An advanced part of the Listening page, folded at first,** holds the
  interruption numbers, shown in seconds (0.7, 0.5 and 4), and the switch
  that keeps the sound of a wrong voice match. An admin sets them there.
- **A save of either page sends only what was edited.** The three
  interruption numbers are one value, so the edited ones go over what the
  server has at that moment.
- **A device's page has the same pause and interruption numbers,** in the
  group "Taking turns". A device follows the household until it gets its
  own; the owner of a personal device can set them too.
- **The AI providers page has no list column,** like Talking, Listening
  and Feedback;
  its page takes the room of the second column.
- **The vendors' AI tools have an own side-bar entry, "AI tools",** right
  after "AI providers", with one card per tool. The Claude Code and Codex
  rows of the AI providers page link to it. A card installs the tool,
  signs in to it and updates it to the new fixed version; signing out and
  removing come later, in small pull requests of their own. The page
  shows Codex's own warning as the quote in
  [harness research](../harness/research.md), without a link for now. See
  [AI providers](../server/ai-providers.md#where-a-subscription-runs).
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

Only admins can open the request timeline, since it shows what people
said.

- **Each request shows what was asked and what was answered,** on its row
  and on its page, for everyone in the household. Of a spoken answer that is
  the part that was heard. Reading another person's words writes one entry
  for that person in [the access log](#the-access-log), for each page of the
  list. A guest is nobody of the household: their words show, without an
  entry.
- **The words are kept in the conversation only.** The timeline knows where
  they are. When a conversation is deleted its words are gone from the
  request list too, and the request itself stays. The list gets at most
  2,000 characters of each.
- **The words of a removed person are not shown,** as long as they are
  removed. Their requests stay in the list, and a restore brings the words
  back.
- **The words are the ones the person saw,** also for a question about an
  email, which the model gets together with which email it is.
- **Some requests show no words,** and their row names the device in that
  place: a voice that was refused, a summary of an email, for which the
  person says nothing, and requests from before this was built.
- **Every tool the assistant used is a step** on the page of the request,
  with its name, when it ran and how it ended. What the tool was given and
  what it gave back is not kept there.
- **A typed request is in the list too,** marked "typed". It has fewer
  steps: when the assistant was asked, its first words and the end. When the
  connection is lost in the middle, the request is in the list too, and ends
  there.
- **A tool that needed an approval** says that it did not run in this
  request. What became of the approval is not on the page.
- **On a household device the person is the one whose voice was
  recognised.** So the Person filter finds those requests too.
- **The list of requests** shows a small strip in each row, made of the
  steps of that request, so that a slow request stands out.
- **The page of one request** shows each step as a bar, placed where it fell
  in time. Each step is recorded with its start and its end, so that steps
  that run at the same time overlap.
- **A screen that an assistant composed** is recorded in it, one row per
  card and no card text. See [A2UI](../a2ui.md). The row of the request has
  a sparkle, and its page says under the step when the card was shown and,
  when it took more than one try, how many times it was written. There is
  no name and no link, so an admin never sees what is on another person's
  card.
- **Clicking a row of the Requests log opens the page of that request,**
  with its bars. It is part of "Admin pages: logs".
- **All four logs filter by person, device and time.** The Audit log has
  one chip more, "Kind of thing". It is whose setting was changed:
  Household, People or Devices. The server filters on it
  (`setting_scope`), together with the other filters and on every page.
  The time filter offers Any time, Today, Last 7 days, Last 30 days and a
  custom range. The four logs sit flat in the side bar after Vault. See
  [the admin panel](../../visual/admin-panel.md).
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
- **Entries are kept for 1 year,** in the access log and the settings
  audit log, like the summoning log.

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
may grow taller for it. The panel's build carries the butterfly's package
itself, because the server gives figures only to a signed-in device. With
the device's reduced motion the butterfly stands still, and
where it cannot be drawn the placeholder character stands in. See [the visual design](../../visual/admin-panel.md). Around it the greeting is shown in a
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
  The household pane also asks for
  [the household's address](../server/networking.md#the-households-address),
  which goes along as `household_address` (decision 2590).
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
- A second save of the AI provider changes the default assistant's
  provider and model, and nothing else of it.
- The model is chosen from the list the provider gives, or typed by name.
  OpenRouter's list needs its key, so opening the list first keeps the
  typed key in the vault. For OpenRouter three examples stand under the
  field, and a press on one chooses it: `google/gemini-3.5-flash-lite`,
  `openai/gpt-5.4-mini` and `anthropic/claude-haiku-5.5`. For Ollama a
  line says how to fetch a first model, with `qwen3:8b` as the example.
  No model is chosen beforehand, and Continue asks for one.
- The mail account pane says under each field what goes in it. "Use
  Gmail" fills in Gmail's server, port and security, and shows in three
  steps how to make an app password, with links to Google's pages. Other
  mail providers get no steps of their own.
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
`setup.speech` with `speech_to_text_provider` and
`text_to_speech_provider`, each `local` (see
[settings](../server/settings.md)),
the voice id `en_US-ljspeech-medium`, which is the voice's file name, and
the language chosen on the welcome step. `ljspeech` (decision 722) is the
voice's short name: people see the voice as `ljspeech`, also once it is
installed, and `en_US-ljspeech-medium` is only its id.

The speech step lists each model it downloads in one row: its name, its
licence, "by <publisher>" with a link, its size and its progress. The
download starts on Continue, and the step waits, with progress shown,
until it is done. When it fails or there is no network, the step shows
an error with Retry and "Skip for now". Set-up can then finish, and the
admin panel offers the download later: a download control in the rows
of the voice selector, and a "Missing" chip with Download on speech to
text on the Listening page. Either Download downloads every model that
is missing, as in the set-up. The models, where they come from and how
they are checked are in
[licensing and hardware](../licensing-and-hardware.md#models-and-notices).

The side bar has an "About" entry. It opens the Licences screen, which
lists the same licences as the client does (see
[licensing and hardware](../licensing-and-hardware.md#models-and-notices)).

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
  the server's own address that the device connected to. The token stands
  after the `#`, which a browser sends to nobody, and the page takes it
  out of the address before it does anything else. The app may add the
  page to open, such as `feedback/<report key>`. It takes the place of the
  token in the address, so the token is not in the browser's history.
- **A quick link never changes who is signed in by itself.** In a browser
  that is signed in as someone else, the panel says who that is and who the
  link is for, with Stay and Switch. It asks the server with
  `admin_link.read`, which does not use the link up. Switch signs this
  browser out and opens the link again, at the page it asked for.
- **The provider list holds the supported providers,** OpenRouter,
  Ollama, Claude Code and Codex. A provider's state is `not_set_up`,
  `ready` or `failing`; what each means per kind of provider, and how a
  test is made, is in
  [AI providers](../server/ai-providers.md#the-provider-list-in-the-admin-panel).
- **An admin sets a device's name and room, not its kind.** The kind
  stays fixed, and the device page only shows it, read-only.
- **An assistant's page assigns it in a group "Assigned to",** in place of
  a "Scope" group. A "Belongs to" select holds Household or one person,
  shown by name and email address, and a "Devices" choice has the labels "All" and
  "Chosen", with a toggle for each device when Chosen is picked. It is
  saved with the Save bar, like the other fields. See
  [the visual design](../../visual/admin-panel.md).
- **The admin panel shows a code where the admin generates it,** so the
  admin can hand it to a person or type it on a device. Once the code is
  used it is never shown again (decision 1516). Only an admin makes a
  sign-in code for a new device, here in the admin panel. A signed-in app
  never shows a code, and there is no `signin.code_for_device`.

- **The admin's read of timers and lists** uses messages in the protocol
  files `timers.rs` and `lists.rs`, handled in `apps/server/src/admin`.
  They are request and reply, not sync, since the admin panel keeps no
  household data.
- **On a feature page an admin sees names and counts only.** The request
  list is a log and not a feature page: there an admin reads what was said
  (see [the request timeline](#the-request-timeline)). For each
  person it shows how many lists and entries they have, without a title,
  and for each household list its name and the number of entries, never
  an entry. The same rule holds for timers, email and the clipboard. Of
  timers, every timer and alarm has its name there, also one a person set,
  as everyone at home can see those; a person's reminders are only
  counted. How the Timers and Lists pages look is in
  [the visual design](../../visual/admin-panel.md).
- **Each admin read of timers and lists that returns another person's
  reminders or lists writes one access-log entry for each such
  person,** with the
  read message as `request_type`, like the
  other admin listings (see [the access log](#the-access-log)). The
  admin's own and the household's things are not logged.

## Open questions

- Which pages get a count in the menu, besides Feedback? (from feedback 91)
- "Somewhere in the menu panel. Doesn't need to be first in the list":
  where in the menu is "Open web app"?
  Reading: a button at the foot of the menu, above "Report a bug or idea".
  (To confirm.)
- Does the request list show the words of a person who was removed?
  Reading: no, not while they are removed. A restore brings them back.
  (To confirm.)
- The admin panel does not get the assistants of its device (decision
  1541). What about their figures and the state of the person's voice,
  which names wake phrases?
  Reading: it gets neither. No page of the panel uses them. (To confirm.)
- In the package "Claude Code and Codex": what can an admin do with an
  installed tool besides install, sign in and update? The owner decided
  that updating to the new fixed version is built in the package, and
  said nothing about signing out and removing.
  Reading: sign out and remove come later, in small pull requests of
  their own. (To confirm.)