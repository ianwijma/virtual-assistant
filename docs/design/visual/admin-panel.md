# Admin panel

How the look applies to the admin panel. Part of
[the visual design](README.md). What the panel does is in
[the technical design](../technical/clients/web-admin.md).

Status: agreed.

## Design

- **It is drawn from the same component library as every client,** written
  in React and TypeScript. See [clients](../technical/clients/README.md).
- **The settings shown follow the permissions of the person and of the
  device,** which the server checks. See [protocol](../technical/server/protocol.md).
- **The layout follows Apple's Settings, in three columns.** The first is
  a narrow glass side bar with the search field and the destinations,
  each with an icon. At its foot, bottom left, sit the button "Report a
  bug or idea" and under it a plain "Sign out" button, each with an icon.
  The second is a plain list of what the chosen
  destination holds, such as the assistants, with a way to add one at
  its bottom. The third is the page of the chosen item, with its path
  above it. Every step stays in view. This is "Three columns, calmer" on
  [the third admin layout board](examples/admin-layout-board-3.html).
- **On a narrower screen fewer columns are in view.** See
  [the visual design](README.md).
- **Before an item is chosen, the third column is quiet:** it shows a
  short summary of the destination.
- **Little is shown at once.** A page shows the high-level things first.
  Detail is one step further in. Every setting can be reached, and none
  is hidden for good, but a person is not shown everything at once.
- **Settings can be searched.** A search field finds any setting by its
  name and leads to it. The results take the second and third columns as
  one wide list.
- **A destination without a list of items has two columns.** For
  Talking or Feedback, the second column is left out and the page takes
  the room. The AI providers page is one of them.
- **It shows the accent of the person signed in,** and the household's
  before anyone is signed in.
- **The audit log offers Undo for every change that can be undone,** also
  after a later change. Undo sets the field back to the value it had
  before that change. A change that cannot be undone has no button, and
  says why.
- **Only admins can open the request timeline,** which shows what people
  said. A row has the person and the device, then what was asked between
  quotes, and the answer under it in the quiet text colour. A typed request
  has the word "typed" after the device. The page of a request has both in
  full above its bars, and each tool as a bar with its name in mono.
- **The page of an assistant shows the character beside its settings,**
  as in "Preview and form" on
  [the admin form board](examples/admin-form-board.html).
- **The list of requests shows a small strip in each row,** made of the
  steps of that request, so that a slow request stands out in the list.
- **The page of one request shows each step as a bar,** placed where it
  fell in time. Steps can run at the same time, and bars show that. These
  are the list of "One strip" and the page of "Bars" on
  [the admin log board](examples/admin-log-board.html).
- **The first-run setup follows Apple's first setup of a device.** It
  opens with a welcome in which the assistant's figure says "Hello". Around
  the figure the greeting is shown in a fixed handful of languages, for
  show, whatever languages the setup itself is offered in. These are "Hello, with the figure" and
  "Hello, in the household's languages" on
  [the welcome board](examples/welcome-board.html), together. Each step is then one calm
  pane, centred on the backdrop: a round symbol, a large title, a short
  sentence, the few fields or choices, a quiet link for the alternative,
  and one wide Continue button at the bottom. Dots across the top
  show the steps, with a back arrow at the top left. This is "Apple
  pane, dots on top" on
  [the second setup board](examples/setup-board-2.html).
- **The first-run setup has six dots, one per pane:** the welcome, the
  mail account, the first admin's code, the household, the AI provider
  and speech. The AI provider and speech each have their own pane. A new
  device's setup keeps its five, with a sixth for
  [recording a voice](voice-enrolment.md#where-it-is) on a person's own
  phone or computer.
- **The sign-in screen of a returning admin** is a "Sign in" card with the
  email field, then the mail code. It is built from the set-up's own email
  and code card, without the step dots. Every member can sign in to the
  panel and manages their own settings and their own things there; the
  panel does not refuse a person who is not an admin (decisions 1091 and
  1092). A member who is not an admin uses the same admin pages, with what they
  have no access to left out: pages, list entries, fields and actions.
  There is no separate design for a member's pages (decision 1093).
- **"Sign in with Google" stands under Continue** on that card, and on the
  one of the apps, once an admin has set Google up. It opens a card with the
  address of Google's page, the code in large letters with "Copy the code",
  "Open Google" as the primary button and the quiet link "Use my email". The
  card goes on by itself. See
  [signing in with Google](../technical/server/google-sign-in.md).
- **The setup of a new device is the same design.** A phone, a tablet or
  a desktop that joins the household is set up with the same panes, in
  the density of that device.
- It uses the compact density. See
  [shape and spacing](shape-and-spacing.md).
- **The figure in the welcome is that of the default household
  assistant.** It is the real butterfly figure, playing its wave in a
  loop, so it waves all the time. Its canvas holds only the butterfly,
  with no background or frame of its own. The welcome may grow taller for
  it.
- **The language is chosen on the welcome itself.**
- **The page of a device also holds** its name and room, which an admin sets, and its kind, which is
  only shown, vibration
  on a phone, the size of the chat's text, and what it is signed in as.
- **The page of a household tablet also holds** in Display a "Night
  screen" choice (Clock / Figure asleep) and, when "Light and dark" is "By
  time", two time fields "Dark from" and "Light from" (with no hours
  stored, the page starts with dark from 21:00 and light from 07:00); "Pinned areas" as drawn in the agreed
  mockup ([admin.html](mockups/admin.html), Kitchen tablet); and a group
  "Kiosk mode" with a switch, which when switched off makes the tablet
  leave kiosk mode. The wallpaper gallery is set by the wallpapers
  package. A household phone has all of this and vibration too. A
  household computer has all of it but the "Kiosk mode" switch.
- **"Pinned areas" has "Its four" and "Pick from".** Taking one off the bar
  leaves its place empty, and the next one picked goes there. It is saved
  only with four. "Pick from" holds the areas, Clipboard included, and
  each household list, such as Shopping. A private list is not shown.
- **A device's row and page say what it is,** with its icon: "Household
  tablet", "Household phone", "Personal computer". One that never said it
  is a "device".
- **The page of a person holds** their name, photo, email address, role,
  accent, devices and assistants. "Invite a person" opens a sheet for an
  email address and a role.
- **A person is shown by name everywhere in the panel.** With no name set,
  the first part of the email address stands in. Where a person is chosen,
  the email address is shown too, as two people may have the same name.
  The name is a field on
  the person's page, and on a member's own page, saved with the Save bar.
- **An admin removes and restores a person on the person's page.**
  "Remove this person" is in the danger section at the foot of the page,
  and asks first in a sheet "Remove <name>?" with Cancel and Remove.
  Removed people sit in a group "Removed" at the bottom of the People
  list. A removed person's page says Removed and offers "Restore".
- **An admin gives a person a sign-in code in person** with the row "Give
  a sign-in code" on the person's page. It opens a sheet with the
  six-digit code in code boxes and "Valid until HH:MM".
- **"Invite a household device" opens a sheet** with "Devices it may add"
  (1 by default) and "Make invite". The sheet then shows the code in code
  boxes and "Type this code on the new device.". Open invites are a group
  "Invites" in the Devices list, each with "Withdraw".
- **A sign-in code or invite code is shown only while it can still be
  claimed.** Once it is claimed, or has run out, it is shown nowhere: not
  in the sheet and not in the "Invites" group.
- **The admin panel shows a code where the admin generates it,** so the
  admin can hand it to a person or type it on a device. Once the code is
  used it is never shown again (decision 1516). Only an admin makes a
  sign-in code for a new device; a signed-in app never shows one.
- **The digest email is chosen in a group "Digest email":** Off, Every hour
  or Every day, and a time in half-hour steps for every day. It is on a
  member's own settings, saved with the save bar, and on the page of a
  person, where it acts at once. The night without an hourly one is two
  times on the Household page. See
  [the digest email](../technical/server/digest-email.md).
- **The pictures of a gallery change every 5 minutes at first,** set per
  gallery from one minute to a day. Photos in the common formats can be
  added; for now they are kept as uploaded, and each covers the whole
  background in its own proportions, with the centre kept.
- **The Listening page holds** speech to text, the sensitivity of the wake
  word, and a button to test each. The sensitivity slider wakes more easily
  the higher it is set. How long Heem waits when a person pauses is three
  choices in the open: Short, Normal and Long. An advanced part of the page,
  folded at first, holds the interruption numbers and the switch for the
  sound clips of wrong voice matches. See
  [the admin panel](../technical/clients/web-admin.md).
- **The Talking page holds** the household's voice, its language and a test,
  the cloned voices and the cloud voices. The voice is chosen with the voice
  and model selector below. Both pages are drawn in
  [figures and voices](#figures-and-voices).
- **The voice and the model of an assistant are chosen with one
  selector,** a core component of the
  catalog: a compact button that shows the provider and the chosen name,
  and a popup (a sheet on a phone) with the providers, a search box and a
  list whose rows are chosen with a click; a voice can be played as a
  preview without choosing it. It replaces the Voice select and the Model
  text field on the assistant's page and the voice select on the Talking
  page. It is designed and approved by the owner before it is built. The
  earlier assistant is a reference only; its code is not ported.
- **The selector is a drill-in.** The popup first shows the providers,
  with Favourites on top and a search box that searches all of them.
  Choosing a provider shows that provider's voices or models in a second
  panel, with a way back. It is the same on a desktop and on a phone,
  where the popup is a sheet. The first version holds favourites, the
  download of a local voice with progress, an editable preview sentence
  and "Use a model by name".
- **The second panel of the selector keeps fixed columns.** Every row has
  the same slots in the same order: download or state, play, favourite
  star, chosen mark. A slot that is not used stays empty, so the controls
  line up in every row and with the first panel. The header reads
  "‹ <provider>", with the close button where the first panel has it. The
  preview sentence sits at the foot of the panel. While a voice downloads,
  its play slot holds the cancel button.
- **Favourites are each person's own.** An admin's stars show only for
  that admin.
- **The model list shows every model the provider reports,** and "Use a
  model by name" takes any model. See
  [AI providers](../technical/server/ai-providers.md).
- **The voice catalogue starts with the Piper voice ljspeech and the
  Kokoro voices.** See
  [text to speech](../technical/voice/text-to-speech.md).
- **The Vault is a side-bar destination after Listening, with a key icon,
  and has two columns, with no list column.** Its page lists the names of
  the stored secrets in one inset list, each with "Replace" and "Remove",
  and "Add a secret" below. A name is shown as stored, for example
  `openrouter_api_key`; friendlier labels for known names can come
  later. "Remove" asks first, in a sheet "Remove <name>?" that says
  "Anything that uses this secret stops working until it is set again.",
  with Cancel and Remove. "Add a secret" with a name that is already
  stored replaces the value without a warning. An admin's GitHub token has
  only "Replace" there.
- **Undo is offered for a changed setting, accent, pinned areas and a
  renamed thing.** It is not offered for removing a person or a device,
  for an approval, for anything that was sent, or for deleted data. The
  log is filtered by person, by kind of change and by date.
- **A request in the log is an item of the list with a small strip of its
  steps under it, the slowest step in the accent.** The page of one
  request shows every step as a bar on a line of time, with its name and
  how long it took.
- **The audit log has one entry per change:** the person's avatar, what
  changed in plain words, the old value struck through and the new one,
  who and when, and Undo at its end or the reason where it cannot be
  undone. Filter chips above are for the person, the kind of thing and
  the time, and a label marks each day.
- **The Summoning log and the Admin access log use the same page as the
  audit log:** the filter chips, day labels and inset list rows. A
  summoning row shows the reason, then time · device · state change ·
  person. An access row shows who read whose things, then time and device.
- **The time filter of the logs offers** Any time, Today, Last 7 days,
  Last 30 days, and a custom range with a start and an end date.
- **Older entries of a log load by themselves on scroll.** When the admin
  reaches the end of the list and older entries exist, the next 200 are
  loaded and added below, and a small line "Loading older entries…" shows
  at the end while they load. This holds for all four logs.
- **All four logs filter by person, device and time.** The Audit log also
  has the chip "Kind of thing": Anything, Household, People or Devices,
  which is whose setting was changed.
- **The thin wait line shows at the top of the page column** while the
  server has not answered a read or a save. On a phone, and in a narrow
  window that shows no page, it is at the top of the screen. It moves
  nothing, shows also for what is meant to take long, such as a test of a
  provider, and goes after 60 seconds at most, or when the page says that
  no answer came. Several requests in a row are one wait. What the panel
  reads again by itself shows no line.
- **The four logs sit flat in the side bar after Vault** for now. The
  "Logs" group heading comes with the frame's own work.
- **The gallery of pictures is a grid with an add tile at its end;** the
  devices that use it show as chips, and removing a gallery is among the
  dangerous actions at the end of its page and acts at once. Removing one
  picture is a change saved with the save bar. The interval at which the
  pictures change has the steps 1, 5 (the default), 15 and 30 minutes,
  1, 6 and 12 hours, and 1 day.
  An added picture waits for Save too: it is in the grid at once, counts
  as a change, and its tile says "Adding" while the save runs. The
  pictures of a gallery can be put in any order by dragging, and the new
  order waits for Save.
- **The Email page has the list of mailboxes beside the page of the
  chosen one,** as on the page for notifications; on a phone one level
  shows at a time. The list has the household's mailboxes and then those
  of people. A mailbox's page holds whom it belongs to, its address, its
  login name, its app password (never shown back), the incoming and the
  outgoing server, what a notification shows, and how long emails are
  kept: 1 day, 1 week (the default), 1 month or 3 months. It is saved
  with the save bar. "Remove this mailbox" is a dangerous action at the
  end.
  - A new mailbox has a "Use Gmail" button, as the first-run set-up has.
    It leaves only "Belongs to", "Gmail address" and "App password", under
    the same three steps to make an app password (decision 2567). "Connect"
    takes the place of the save bar: it tries the account at once. When it
    is refused, one line says what is wrong, such as that an app password
    has 16 letters. When it works, the mailbox opens with "Connected" at the
    top, and everything else can be changed there. "Use another mail
    account" puts back what was typed before.
  - For another provider a line of help stands under the app password and
    the servers. It gets no steps of its own.
  - A household mailbox has no choice for what a notification shows, only
    the line that it says "New email".
  - "With summary" warns when no model for background work is set, since
    only the subject is shown then.
  - Another owner, address, incoming server or login name makes it a new
    mailbox. The page warns that the kept emails are deleted, and asks
    for the app password again.
  - A shorter kept time than the saved one shows a warning under the
    choice, for one mailbox and for all household mailboxes: saving
    removes the emails kept for longer, and they stay in the mailbox at
    the mail provider.
  - Before a mailbox is chosen, the page shows the model for background
    work, with a button that leads to where it is set, and one choice
    that sets the kept time on every household mailbox.
  - The account that sends the sign-in codes is not on this page.
  - On a wide screen, pressing "Email" in the side bar again leads from an
    open mailbox back to the page with the household's choices.
- **The model for background work is set on the AI providers page** and
  shown on the Email page. It is chosen with the selector that already
  combines the provider and the model, and saved with that page's save
  bar. While none is set the page says "Not set. No email text goes to
  an AI."; with one set it says to which provider the text of new emails
  is sent. The selector lists the providers that are set up and that the
  server can use for background work: OpenRouter and Ollama. A "Use no
  model" button under it takes the model away again. When the model
  belongs to a provider that is no longer set up, the page says
  "<Provider> is not set up. No email text goes to an AI." The leave sheet
  calls a changed model "This provider", as for the other changes of the
  AI providers page.
- **The Clipboard page holds one choice, "Keep history":** forever (the
  default), one year or one month, saved with the save bar. A shorter
  time than the saved one shows a warning under the choice: saving
  removes everything older from everyone's history, pinned items stay,
  and it cannot be undone. Below it stand the number of items and the
  size of the text kept, for everyone together. No one's history is
  shown.
- **The Live information page sets up the web search and the weather.** It
  has three groups, saved with the save bar:
  - "Web search": the address of the household's SearXNG, and the most
    searches a day, with the count of today under it.
  - "Weather": a selector with No weather, OpenWeather and MET Norway.
    Under it stands only what the chosen one needs: the key, or the name
    and contact with a link to the terms.
  - "Your town": the town with a Remove button, and a field that finds
    another one while typing.

  The first two groups have a test button. It tries what is saved, so it
  waits while something is not saved. See
  [live information](../technical/modules/live-information.md).
- **The Usage page has a group for each service that is set up,** in the
  open: a line with a bar for every limit, how much is used at its end, and
  "Starts again" with the time under it. A service that tells only what is
  left has the amount without a bar. One that does not tell says why in a
  quiet line. "Warn below" stands with Cartesia and Deepgram, the optional
  "Admin key" with Cartesia, and "Warn at", in percent, in a last group
  "Warnings". They are saved with the save bar. See
  [usage limits](../technical/server/usage-limits.md).
- **The Google sign-in page has the four steps to do at Google,** until a
  client ID is saved, then the fields "Client ID" and "Client secret" and a
  test button. They are saved with the save bar.
- **A person's own page has the group "Google accounts"** once Google is set
  up: a row for each linked account with "Remove", and "Link a Google
  account", which shows the same code in its place. An admin does not see it
  on the page of somebody else.
- **The Timers page names what is set at home and counts each person's
  reminders.** It has two groups:
  - "Household" has a row for every timer and alarm, and for the reminders
    set when nobody was recognised: the icon of its kind, its name, who
    set it as the second line, and its kind at the end. Those of nobody in
    particular come first; each part goes timers, alarms, reminders. An
    alarm that is off is dimmed and says "Alarm, off". One without a name
    says so, such as "Timer without a name".
  - "People" has a row for each person with their avatar and how many
    reminders they have, or "No reminders". What a reminder says is never
    shown.

  An admin only looks: nothing on it can be pressed. With nothing set the
  first group says "Nothing set". One set by a person who was removed says
  "A removed person".
- **The Lists page has the shape of the Timers page.** "Household" has a
  row for each list the household shares, with its name and at the end how
  many entries it has. "People" has a row for each person with their
  avatar and how much they keep on lists of their own, such as "3 lists,
  14 entries", or "No lists". No name of a person's own list and no entry
  is shown, and nothing on the page can be pressed.
- **Leaving a page with unsaved changes asks first.** A page tells the
  frame of its unsaved changes through its `onUnsavedChanges` prop. The
  frame (S6 Admin panel) shows the leave sheet before it switches to
  another destination in the side bar.
- **The page of an assistant has the character card beside its
  settings,** which stays in view while they scroll. On a narrow screen it
  stands above them and scrolls away with them.
- **The page of an assistant has a group "Assigned to"** in place of a
  "Scope" group. It holds a "Belongs to" select (Household, or one
  person, shown by name and email address, or by the whole email address
  when no name is set) and a "Devices" choice with the labels "All" and
  "Chosen", with a toggle for each device when Chosen is picked. It is saved with the Save bar, like the other fields.
- **The list of assistants may show a still picture of each figure.**
  The rule of one character on a screen is about live characters.
- **At the width of a phone the destinations are a plain list under the
  search field.**
- **A new device is set up in five short steps:** a welcome; finding the
  home server; personal or household; signing in with an email address and
  a code in six boxes, or an invite code; and a last pane for its name,
  its room and the microphone. A code that is refused or has run out
  shakes, says why in one line, and offers to ask an admin for a new one.
- **A device finds the home server on the network,** with a typed address
  or a QR code as the fallback. See
  [pairing](../technical/server/pairing.md#finding-the-server).
- **Set-up starts with the default speech to text and voice and
  recommends others.** See
  [speech to text](../technical/voice/speech-to-text.md) and
  [text to speech](../technical/voice/text-to-speech.md).
- **A referral link is marked as one: the words "Referral link" after the
  link, in the small muted text style.** See
  [licensing](../technical/licensing-and-hardware.md#referral-links).
- **An admin is told that an update is ready,** and can accept it or skip
  this version. See
  [the server](../technical/server/README.md#installing-and-updating).
- **A backup overview lists the database copies made before updates:**
  when each was made, for which version, and its size. An admin removes
  a copy there. A copy is removed by itself after 90 days; an admin can
  set another period (30, 90, 180 or 365 days), or switch the removal
  off. Removing one copy by hand is a dangerous action: it acts at once,
  after the word is typed, and never goes through the save bar. See
  [the server](../technical/server/README.md#installing-and-updating).
- **A features page hides the frame's middle list column and uses one
  wide column,** because it brings its own inner list. Feedback moves
  from the frame's fixed list into the features entry.
- **The vendors' AI tools have an own side-bar entry, "AI tools",** right
  after "AI providers". Its page has one card per tool. The Claude Code
  and Codex rows of the AI providers page link to it.
- **Signing in to a vendor's subscription, Claude or Codex, warns** that
  shared household use can lead to the vendor closing the account.
- **The Claude sign-in also states Anthropic's own rule:** its terms do
  not allow another application to offer the sign-in of a Claude plan or
  to send requests through it. See
  [AI providers](../technical/server/ai-providers.md#where-a-subscription-runs).
- **A table for logs is not needed for now.** Requests and the audit log
  are rows.
- **A request that composed a screen carries a small sparkle in the accent
  after its name,** and a line on its page that says when it was shown and
  how many times it was written, without a name or a link. A failed request
  shows the word Failed in the danger colour.
- **A change that was undone stays in the audit log,** dimmed, with the
  word Undone, and a new entry says "Alex undid: ...". An undo is itself a
  change in the log, with its own Undo.
- **The sizes and small behaviours of the gallery, the character card, the
  set-up pane and the accent picker** are in
  [components](components.md#the-composed-components).

- **The Conversations page holds the household's two conversation
  settings** (decision 2222): "After an answer" (The assistant decides /
  Continuous) and "Closes after a silence of" in seconds. It is a
  side-bar destination of its own. The page of a household device has the
  same two fields in a group "Spoken conversations", following the
  household. On a personal device only its owner sees "After an answer",
  and it does not follow the household (decision 2235).
- **The Conversations page also holds the household's time for cards,** in
  a group "Cards" with the field "Asked-for cards stay large for" in
  seconds, 1 to 300. It cannot be 0: large cards cannot be switched off.
  The page of each device has the same field, following the household.
- **The Household page holds the time zone and the way of talking.** It is a
  side-bar destination of its own, above Conversations. "Time at home" has
  the field "Time zone" with the time there now under it. While the zone
  was taken from a device, a line under it asks "Taken from your device. Is
  this right?" with the button "Yes, this is right". "How assistants
  talk" has the text every assistant follows, filled with Heem's own words
  until the household writes others; "Use Heem's own words" puts them back.
  The page of an assistant has the field "Way of talking" under
  Personality. Empty, it follows the household.
- **The set-up's household step asks for the time zone,** under the name.
  It starts as the browser's own.
- **Under that it asks for the household's address** (decision 2597), in the
  field "Address", filled with the number address of now. Under the field:
  "Keep this address fixed in your router, or enter a domain name you own."
  When the address does not lead to the server, a warning says "This address
  does not lead to this server yet. You can go on, but devices will not find
  it there until it does.", and the button is "Continue anyway" (decision
  2598). See [networking](../technical/server/networking.md#the-households-address).

## Figures and voices

How the page of an assistant, the figures and the cloned voices look. The
owner chose each from a picture on 2 January 2027. What they do is in
[custom figures](../technical/figure/custom-figures.md) and
[voice cloning](../technical/voice/voice-cloning.md). The fox in the
pictures is a stand-in.

- **Figures is a side-bar destination right after Assistants.** Talking and
  Listening take the place of Speech, in that order.

### The page of an assistant

![The page of an assistant, in sections](mockups/own-assistant/assistant-page.webp)

- **Everything is on one page, in groups with a heading each:**

  | Group | What is in it |
  |---|---|
  | Name | The name and the wake phrases |
  | Figure | The figures as picture tiles, then the look, such as the wing pattern |
  | Voice | The voice, "Clone a voice", the language, and for a voice of ElevenLabs its model, stability and similarity |
  | Character | Personality and way of talking |
  | Brain, Recognising voices, Abilities, Assigned to, and the dangerous actions | As before |

- **"Add a figure" is the last tile,** and "Clone a voice" stands under the
  voice. Each opens what the Figures page and the Talking page open. So an
  assistant of one's own is made from this one page. Only an admin has them.
- **A cloned voice has the chip "Cloned".**

### Talking and Listening

![The Talking page, with the cloned voices](mockups/own-assistant/talking-page.webp)

- **The cloned voices are a group on the Talking page,** under the
  household's voice: a row with the name, the company, whose voice it is and
  a play button, and "Clone a voice" at the end. A row opens to rename the
  voice, to see who uses it, to delete its recordings and to remove it.
- **The cloud voices and their keys** are the group under it.

![The Listening page](mockups/own-assistant/listening-page.webp)

### Cloning a voice

![Cloning a voice in four steps](mockups/own-assistant/clone-a-voice.webp)

- **It is a sheet with one step at a time:** whose voice it is, with the
  permission; record or upload; which company; listen, and choose the
  assistants that get it.
- **Uploading has the same list and the same bar as recording,** without
  sentences to read. The files can be put in another order.
- **A tick for a permission keeps its words plain.** The checkbox of the
  component library draws a line through what is ticked, as on a list. It
  gets a form without that line.

### The Figures page

![The Figures page, with a figure on its stage](mockups/own-assistant/figures-page.webp)

- **A list of the figures, and the chosen one large and moving,** as on the
  Assistants page. Under it are its looks as tiles, its tags with a play
  button each, and its author, licence, version and who uses it. "Add a
  figure" stands at the foot of the list, and the kit to make one is offered
  beside it.
- **A figure that comes with Heem cannot be removed,** and says so.

![The review before a figure is added](mockups/own-assistant/add-a-figure.webp)

- **Before a figure is added the admin sees everything:** the picture, the
  facts, the warnings, the looks, and every tag with the text the AI model
  gets, a play button and a switch to leave it out. Then Add.
- **With more than 20 tags switched on there is a warning,** in the same bar
  as "Heavy model": "24 moves, about 480 tokens in every answer. It gets hard
  for an AI model to pick the right one." It goes away when enough are
  switched off. Add works all the same.

![Three files that cannot be added](mockups/own-assistant/figure-refused.webp)

- **A file that cannot be added says why,** in one sentence that tells what to
  do, with "Choose another file".

## Open questions

- How does an admin get from an open mailbox back to the page with the
  household's choices, on a wide screen?
  Reading: by pressing "Email" in the side bar again.
  (from the Admin pages: features of milestone 3 run)
- What does the page say when the model for background work belongs to a
  provider that is no longer set up?
  Reading: "<Provider> is not set up. No email text goes to an AI."
  (from the Admin pages: features of milestone 3 run)
- What does the leave sheet call a changed model for background work?
  Reading: "This provider", as for the other changes of the AI providers
  page.
  (from the Admin pages: features of milestone 3 run)
- Which providers does the selector of the model for background work list
  (decision 2087 says those that are set up)?
  Reading: only those that are set up and that the server can use for
  background work, so not Claude and Codex, which the server refuses.
  (from the Admin pages: features of milestone 3 run)
