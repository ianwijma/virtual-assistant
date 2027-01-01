# The plan for the third feedback

The 24 reports that were open in
[the feedback repository](https://github.com/ianwijma/virtual-assistant-feedback/issues)
on 31 December 2026, in categories, with their causes and the threads that
fix them.

Status: a plan. The owner starts every thread. The owner's answers are
decisions 2812 to 2824. The readings and the questions that a thread asks
itself (221 to 223) are under "The third feedback" in
[the open questions](open-questions.md).

The causes were read in the code. Nothing was run on a device. "Not proven"
marks a cause that the thread has to reproduce first.

## The reports in categories

Size: S is one small pull request, M is one larger or a few, L is several
parts.

### Talking with the assistant

| Report | Kind | Cause | Size |
|---|---|---|---|
| 81 No hang-up after goodbye | Bug | The assistant can end a conversation, but the server ignores that in a call started with a button. It does close the stored conversation, so the call goes on without its memory | S |
| 86 Keeps correcting itself | Bug | Not proven. An answer that was cut off is stored without a mark, a failure is stored as the assistant's own words, and no rule tells it to leave old answers alone | M |
| 80 Voice not recognised on all devices | Bug | Not proven. An unlocked phone or tablet still matches the voice, against decision 2587 ([issue 946](https://github.com/ianwijma/virtual-assistant/issues/946)). The voice samples of a person are not kept per microphone | M |
| 85 Choose the speech-to-text model | Wish | Heem offers only one Parakeet model | M |
| 77 Train the wake word per device | Wish | Designed (decision 191), not built | L |

### Finding people and devices

| Report | Kind | Cause | Size |
|---|---|---|---|
| 87, 88 "Ian's iPhone" is not found | Bug | Not proven. Only the whole name matches, apart from capitals, and the assistant is not told which names exist. So "Pixelphone" finds nothing. Why the device picker was empty is not known | M |
| 93 No guest mode on a household device | Bug | Not proven for this device. A guest is helped only when the assistant, the household and the device all allow it. Only the first assistant starts that way, and the admin panel shows none of the three switches | S |
| 75 Cannot find or email people at home | Bug | There is no tool to look up people, and email can only reply | M |

### Reporting

| Report | Kind | Cause | Size |
|---|---|---|---|
| 73, 74 Asked to approve your own report | Bug | Likely: a report counts as sending a message, so it needs approval once the chat has read something from outside, such as a web search. The reports do not say what came before | S |
| 90 A report cannot be rejected | Bug | There is no way to reject one | M |
| 82 The chat is not in the report | Bug | The report tool does not know which chat it is in | M |
| 79 Report something from an earlier day | Bug | There is no date field, and log lines are kept in memory only | S |
| 78 Add to a report that was sent | Wish | Does not exist | M |

### Screens

| Report | Kind | Cause | Size |
|---|---|---|---|
| 72 No way out of the settings on the phone | Bug | There is no Back on the screen. Why the back button closes the app is not proven | S |
| 71 The iPhone zooms in on a field | Bug | Safari zooms in on text below 16 px. The fields use 15 px, or 13 px | S |
| 91 A count in the admin menu | Wish | The shared side bar can draw a count. The admin panel draws its own menu, without one | S |
| 92 When a device was last online | Wish | It is not stored | S |

### New abilities

| Report | Kind | Now | Size |
|---|---|---|---|
| 76 Summary of recent emails | Wish | Search works by whole day in UTC. It gives at most 10 kept emails without their text, and looks at the mail provider only when none is found | M |
| 84 What the device knows | Wish | Time and time zone are given already. Location is not | M |
| 83 A weather card | Wish | The model draws a new card each time | M |
| 89 Search for images | Wish | The search gives text only | L |
| 15 Calendar and maps | Wish | Nothing yet. Web search and weather are done | Later |

### Found in the logs, not reported

| Fault | Cause | Size |
|---|---|---|
| "Sorry, something went wrong", with no clear reason in the log | The log gives only the kind "Other", and an HTTP status when there is one. The rest is left out for privacy | S |
| Cartesia answers 402 | A payment problem, perhaps used up credit. The admin reads only that the voice could not speak | S |

## The threads

Two threads run at the same time at most. The bugs come first, then the
wishes. The two threads of a round work in different folders, except where
a thread says how a shared file is handled.

| Round | Thread | Reports | Needs |
|---|---|---|---|
| 1 | [Goodbye and corrections](#1-goodbye-and-corrections) | 81, 86, both log faults | |
| 1 | [Out of the settings, and no zoom](#2-out-of-the-settings-and-no-zoom) | 72, 71 | |
| 2 | [Names and guests](#3-names-and-guests) | 87, 88, 93 | |
| 2 | [Reports without friction](#4-reports-without-friction) | 73, 74, 90, 91 | |
| 3 | [Complete reports](#5-complete-reports) | 82, 79, 78 | Thread 4 |
| 3 | [Who speaks, and the speech model](#6-who-speaks-and-the-speech-model) | 80, 85 | |
| 4 | [Email and people](#7-email-and-people) | 75, 76 | Thread 3 |
| 4 | [What a device tells](#8-what-a-device-tells) | 92, 84 | |
| 5 | [Weather and pictures](#9-weather-and-pictures) | 83, 89 | Thread 8 |
| 5 | [Train a device](#10-train-a-device) | 77 | Thread 6 |

Report 15 is not in a thread. The calendar and the maps are later projects.

A release candidate after round 2 brings the most annoying bugs to the
owner's test server. The owner makes it.

### 1. Goodbye and corrections

- The log names a more exact, fixed reason and the provider for a turn that
  fails, without private words. This goes first, as it helps to find the
  rest.
- A 402 from a cloud voice tells the admin that there is a payment problem
  at the company, such as used up credit.
- A goodbye ends the call: the server sends `voice.closed` after the
  farewell, and the devices show that it ended.
- The fixed instructions say: correct an earlier answer only when asked, or
  when it matters now. An answer that was cut off is marked so in the
  history, and a failure sentence is not given to the model as its own.

Owns: `apps/server/src/conversation`, `apps/server/src/summoning`,
`apps/server/src/harness`, `apps/server/src/bootstrap/voice_session.rs`,
`crates/voice/src/cloud`, the error kinds in `crates/core/src/ports` and
`crates/ai`.

Done when: "Bye-bye" in a call ends it, a long conversation with a cut-off
answer brings no unasked correction, and a failed turn has a reason in the
log.

### 2. Out of the settings, and no zoom

- Reproduce the back button on a release build for Android first. A failure
  to listen for it is logged.
- The settings on the phone get a Back on the screen.
- The web app and the admin panel never zoom (decision 2825). This is built,
  without a change to the size of the text, and is still to be tried on the
  owner's iPhone.

The Back changes what a person sees, so it gets a picture of before and
after.

Owns: `packages/app-frame`, `apps/client/src/tauriPlatform`.

Done when: The back button and Back both leave the settings on a phone, and
nothing zooms in Safari on the owner's iPhone, by a field or by two fingers.

### 3. Names and guests

- The assistant gets the list of the person's own devices, with the name and
  the kind of each, web apps too. "My iPhone" finds "Ian's iPhone", and "my
  phone" asks which one when there are more (decision 2817).
- A name of a person or a device matches without regard to apostrophes,
  spaces and capitals. When none or several fit, the assistant gets the
  names it may choose from.
- A web app tells home at sign-in whether it runs on a phone, a tablet or a
  computer, beside its own form. This message goes first, in a small pull
  request of its own.
- Reproduce the failed names, "Ian's iPhone" and "Pixelphone", and the empty
  device picker, then fix them.
- The page of a household assistant gets "Answers guests", on for a new one
  (decision 2818). The assistants that exist keep what they have, until an
  admin turns it on. The pages of the household and of a household device get
  "Guests allowed".

Owns: `crates/core/src/notifications`,
`crates/modules/src/notifications`,
`apps/server/src/bootstrap/notifications.rs`,
`apps/server/src/identity/device_forms.rs`, `crates/protocol/src/signin.rs`,
the sign-in of `apps/web-voice`, `apps/server/src/a2ui`,
`apps/web-admin/src/pages` for assistants, household and devices. It uses the
pages as the admin frame opens them now, and leaves
`apps/web-admin/src/frame` to thread 4.

Done when: "Send a notification to my iPhone" arrives on "Ian's iPhone",
"my phone" asks which one, the picker shows the devices, and a guest gets an
answer on a household device with the three switches on.

### 4. Reports without friction

- Making a report asks no approval. An admin still reviews it.
- An admin can reject a report, and bring it back for 30 days. After that the
  server deletes it with its pictures.
- The menu of the admin panel shows how many reports wait. Which other pages
  get a count is asked in the thread, with a picture.

Owns: `crates/modules/src/feedback`, `apps/server/src/feedback`,
`crates/protocol/src/feedback.rs`, `apps/web-admin/src/pages/features`,
`apps/web-admin/src/frame`.

Done when: A report made after a web search is filed without a question. A
rejected report leaves the list, lowers the count and can be brought back,
and it is gone with its pictures after 30 days.

### 5. Complete reports

Three parts, each a pull request: the chat goes along, the date and the time
of each log line, and adding to a report that was sent.

Owns: `apps/server/src/feedback`, `crates/protocol/src/feedback.rs`,
`crates/modules/src/feedback`, `packages/screens/src/feedback`,
`apps/web-admin/src/pages/features`, the feedback preview in `packages/ui`,
the conversation's key in `crates/core/src/ports/tool.rs` and where
`apps/server/src/conversation` fills it, and the places that make the log
lines of a report in `apps/client`, `apps/web-voice` and `apps/web-admin`.

Done when:

- A report made in a chat holds its last 10 lines and no more. The assistant
  says so, and the person and the admin can each take a line out.
- A report can be dated yesterday, and each log line has a time.
- A person adds to a report, and an admin reviews it first. Then it is a
  comment on the issue, or part of the report when there is no issue yet.

### 6. Who speaks, and the speech model

- The owner says that several things go wrong: who speaks, the wake word and
  the words that are written down. The thread first asks which devices these
  are, and looks at each fault there.
- Build issue 946: an unlocked phone or tablet takes every voice as its
  owner's. The message in which the phone says that it is locked or unlocked
  goes first, in a small pull request of its own.
- The Speech page offers the Parakeet models in a list. The thread first
  checks which ones can be run, and puts the list to the owner.
- The warning on that page for a missing model also counts for the chosen
  Parakeet model.

Owns: `apps/server/src/bootstrap/voice_session.rs`,
`apps/server/src/bootstrap/speech.rs`, `apps/server/src/models`,
`crates/voice/models.toml`, `apps/web-admin/src/pages/speech`, a message in
`crates/protocol`, the lock state in `apps/client`, the pages Listening and
Your voice in `packages/app-frame`.

Done when:

- An unlocked phone takes every voice as its owner's.
- On a locked phone the wake word works for the owner's recorded voice only.
  The held key and a call count as the owner's, and in a conversation that
  listens on another voice is a guest
  ([summoning](design/technical/voice/summoning.md)).
- A model chosen in the list is the one that writes down the request.

### 7. Email and people

- A tool that lists the people of the household.
- A tool that sends a new email to a person of the household, with approval.
  It is built so that other addresses can follow later. It goes from the
  person's own mailbox (decision 2824).
- A tool that gives the emails of the past 24 hours with a short text of
  each, in the household's time zone, and says when there are more.

Owns: `apps/server/src/email`, a people module in `crates/modules`.

Done when: "Any new emails today?" gives a summary, and an email to a
person of the household arrives after approval.

### 8. What a device tells

- The server keeps when each device was last online, and the device list and
  the device page show it.
- A device can share its exact place, when that is turned on.
- What else a device can share, and what "show the time as well" means, are
  asked in the thread.

Owns: a table and its migration, the moments of connecting and leaving in
`apps/server/src/connection`, `apps/server/src/admin/devices.rs`,
`apps/web-admin/src/pages` for devices, a device context file in
`crates/protocol`, the permission and the place in `apps/client` and
`apps/web-voice`, what a turn is told in `apps/server/src/harness`, and the
weather by place in `apps/server/src/live_information`.

Done when: A device that is off shows when it was last online, and "What is
the weather here?" uses the place of the device.

### 9. Weather and pictures

- Several designs of the weather card come first, and the owner chooses.
- The server fills the weather card, so it looks the same each time.
- An image search, and a card that shows its pictures. The assistant gives
  only the ids of results, and the server fetches the pictures
  ([A2UI](design/technical/a2ui.md#untrusted-content)).

Owns: `crates/modules/src/live_information`,
`apps/server/src/live_information`, a weather and a picture
component in `packages/ui`, their cards in `apps/server/src/a2ui`.

Done when: "What is the weather?" shows the chosen card, and "Show me
pictures of a red panda" shows pictures.

### 10. Train a device

- The screens are designed first.
- Each device is trained on that device itself, with one and the same
  training in the web app, the phone app and the desktop app.
- A person says the wake words to the device from several places. The server
  keeps the spellings it heard and the voice samples for that device.

Owns: `apps/server/src/enrolment`, a table and its migration, the training
screens in `packages/app-frame`.

Done when: A device that missed the owner's voice before picks it up after
the training.
