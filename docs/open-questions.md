# Open questions

Every open question, in one list, sorted from what matters most now to
what can wait. This is the document the owner answers from. Each question
also sits at the end of the design document it belongs to, which is linked
after the question. A question that sits in two design documents is listed
once here.

## How the list is sorted

| Part | What is in it | Who moves it forward |
|---|---|---|
| [To confirm](#to-confirm) | Readings of earlier answers, and answers an agent suggests | The owner. A reading stands unless it is wrong. A suggested answer needs approval |
| [1. Now](#1-now) | Questions that shape the data, the protocol, who may do what, or what the first release contains. A late answer means rework | The owner |
| [2. Next](#2-next) | Questions that shape one part. Each is needed before that part is designed in detail | The owner |
| [3. Later](#3-later) | Details and numbers that can be settled while building | The owner |
| [4. Proposals to review](#4-proposals-to-review) | High-level designs written as proposals | The owner agrees or corrects |
| [5. To research](#5-to-research) | Questions that need investigation, not an opinion | An agent researches, the owner agrees |
| [6. Visual design](#6-visual-design) | Questions about the look and feel | The owner, in a separate thread |

A new question is placed in the part it fits, not at the end.

## The flow

This is how a question moves from open to decided.

1. **The owner answers** one or more questions from this list, by number,
   in any order and as loosely as they like.
2. **The answer is written into the design.** It goes into the design
   document the question belongs to, as part of the design itself.
3. **The question is removed** from this list and from the "Open
   questions" section of that design document.
4. **A line is added to [decisions.md](decisions.md),** naming the design
   document the decision is written into.
5. **Follow-ups are added here.** If the answer raises a new question, it
   is added to this list and to its design document. If the answer had to
   be interpreted, the reading goes under "To confirm".
6. **Nothing is asked in the thread.** The owner is not asked to clarify
   an answer in conversation. Follow-ups go into this list first. The
   lead agent then puts them to the owner through the question input, as
   [AGENTS.md](../AGENTS.md#open-questions) describes.
7. **The change is committed** as one change: the design, this list and
   the decisions log together.

Rules that go with the flow:

- A question is never decided by anyone but the owner.
- Two kinds of item sit under "To confirm". Each is marked "Reading" or
  "Suggested answer".
- A reading is how an earlier answer was understood. It stands as written
  in the design until the owner corrects it. No reply means it is
  accepted.
- A suggested answer is an agent's proposal for an open question. It is
  not written into the design. It is decided only when the owner approves
  it, and nothing is built on it before that. No reply does not mean it
  is accepted. How it is recorded and put to the owner is in
  [AGENTS.md](../AGENTS.md#open-questions).
- A question that needs investigation, not an opinion, stays in the list
  until the research is done and the owner has agreed to the outcome.
- Numbers are for answering by number. They change when the list changes,
  so answer against the current list.

Planning order: the technical details first, then modules. The roadmap
comes after that.

## To confirm

These are readings of earlier answers and answers an agent suggests. A
reading stands as written in the design unless corrected. A suggested
answer waits for the owner's approval. Earlier readings are confirmed by
the owner.

1. What does decision 727 mean by "until then GNOME shows the system's
   notifications"? On GNOME the app also needs to be the notification
   service.
   Reading: with our GNOME extension enabled, the app is the notification
   service on GNOME too. The extension hands the name
   `org.freedesktop.Notifications` to the app. Before GNOME 49, GNOME
   Shell releases the name. From GNOME 49 a separate GNOME helper process
   owns it, which the extension cannot release, so the extension ends that
   process, and starts it again when the extension is disabled. On GNOME
   42 too a separate GNOME helper may own the name (review finding), so
   the extension hands over whatever owns it.
   Reading: the extension supports a wide range of GNOME versions, older
   ones included, because the owner uses an older GNOME; the build for
   GNOME before 45 is tested in a real older shell, not only
   syntax-checked.
   (from 2. Next) [desktop]
2. In the package "Claude Code and Codex": what can an admin do with an
   installed tool besides install, sign in and update? (The owner decided
   that updating to the new fixed version is built in this package, and
   said nothing about signing out and removing.)
   Reading: sign out and remove come later, in small pull requests of
   their own.
   [admin panel] [ai providers]
3. In the package "Claude Code and Codex": how is a test of Claude Code
   or Codex made, as they have no key and a chat call would use the
   person's subscription? (Decision 1809 says "set up" means installed
   and signed in, and says nothing about the test.)
   Reading: for Claude Code and Codex the test is the tool's own check
   (installed version and signed in), not a chat call.
   (from decision 1809) [ai providers]
4. In the package "Cloud speech": what does the ElevenLabs link show
   until the owner has a referral address? The owner (19 December 2026,
   dictated): "No, leave it for now. Just have it linked to the websites
   for now until we update the actual referral links."
   Reading: until the owner gives a referral address, the link goes to
   the plain ElevenLabs website, `https://elevenlabs.io`. As that address
   is not a referral link, the words "Referral link" are not shown next
   to it; they show as soon as the address is a referral address. With
   the plain address the two pull requests (#565, #566) may be merged.
   (from 3. Later) [licensing] [admin panel]
5. Push-to-talk: what does pressing do while the reply plays? The owner
   chose "Stops when you speak: the reply plays on until you really say
   something, then it stops" (decision 1982).
   Reading: while the key is held, the reply stops for good at the first
   recognised words, without the 2 seconds of speech of decision 1100,
   which stay for speech without the key. With a recogniser that gives no
   text while someone speaks, that is the first short pause or the
   release. A tap, or a hold with no words, leaves the reply playing to
   its end. Words said from the press on belong to the request, also
   those said before the reply stopped. The reply's own sound does not
   count as words. (from decision 1982) [summoning]
6. Push-to-talk: what does pressing do while the assistant is still
   thinking? The owner approved that the new request replaces the one
   being worked on (decision 1983).
   Reading: the request being worked on is replaced only once words are
   said in the hold. A tap while thinking changes nothing.
   (from decision 1983) [summoning]
7. Push-to-talk: what does pressing do during a call started with a
   button (`call.start`)?
   Reading: the press is ignored, since a call listens without a wake
   word until End. The call still answers at each pause.
   (from the review of #613) [summoning]

### Cards an assistant composes

8. An assistant may use all of A2UI's basic catalogue (decision 2046).
   What then protects against untrusted content?
   Reading: the rule under "Untrusted content" still holds. Text always
   shows as plain characters, never as markdown. The server refuses a
   card with `Image`, `Video`, `AudioPlayer` or `openUrl` as long as
   content from outside is in the history the model is given, which is
   normally the rest of the conversation. A new conversation starts
   clean. Finding music in a media source counts as content from outside
   too. The media player card and the email card stay allowed: an
   assistant gives them only an id, never an address. For a YouTube item,
   Heem itself makes the address of YouTube's player from the video's id.
   (from decision 2046) [a2ui]
9.  How does "Open in mail" on the desktop use the default mail opener
    (decision 2050)?
    Reading: the desktop looks up the system's default handler for mail.
    An application is asked to open that exact message by its
    Message-ID, through a `mid:` link; when the handler is a browser, the
    message is opened in Gmail by a search on its Message-ID. When nothing can open it, one
    line says so. (from decision 2050) [email]
10. Where does a sender's address that is too long for its line start
    (decision 2059)?
    Reading: at its end, as the domain that counts stands there. An edge
    where the line goes on is faded. Otherwise a long address could look
    like that of a bank until it is scrolled. (from decision 2059)
    [components]

### Updates and backups

11. In the package "Updates and backups": where are the ignored version
    and the removal period of the database copies kept? (The design says
    "a version that an admin has ignored is a setting", and the settings
    catalogue lists neither.)
    Reading: both are kept in tables of the update package's own
    (`update_skipped_versions` and `database_copy_removal`), not in the
    settings catalogue. An admin changes them through the update
    messages.
    (from the Updates and backups run) [server]
12. In the package "Updates and backups": which icon and word does the
    update notice get in the list of notifications? The design does not
    say.
    Reading: the icon of two arrows in a circle (`ArrowsClockwise`) and
    the word "Update", until the visual design of the notice says
    otherwise.
    (from the Updates and backups run) [described screens]

### Accents of the household and a device

13. A device's own accent is shown also when the signed-in person has an
    accent of their own (decision 2101). Does that hold on a household
    tablet too, when it recognises a person's voice?
    Reading: no. Nobody is signed in on a household tablet, so the
    recognised person's accent still shows there while the conversation
    lasts, also when the tablet has an accent of its own.
    (from decision 2101) [colour]

### Admin pages: features of milestone 3

14. How does an admin get from an open mailbox back to the page with the
    household's choices, on a wide screen?
    Reading: by pressing "Email" in the side bar again.
    (from the Admin pages: features of milestone 3 run) [admin panel]
15. What does the page say when the model for background work belongs to
    a provider that is no longer set up?
    Reading: "<Provider> is not set up. No email text goes to an AI."
    (from the Admin pages: features of milestone 3 run) [admin panel]
16. What does the leave sheet call a changed model for background work?
    Reading: "This provider", as for the other changes of the AI
    providers page.
    (from the Admin pages: features of milestone 3 run) [admin panel]
17. Two admins put the same pictures of a gallery in another order. Which
    order holds (decision 2091 covers added and removed pictures only)?
    Reading: the one of the last admin to save.
    (from the Admin pages: features of milestone 3 run) [wallpapers]
18. Which providers does the selector of the model for background work
    list (decision 2087 says those that are set up)? The server can use
    only OpenRouter and Ollama for background work, and refuses Claude and
    Codex.
    Reading: only those that are set up and that the server can use for
    background work, so not Claude and Codex.
    (from the Admin pages: features of milestone 3 run) [admin panel]
19. When Save stops because somebody else changed the gallery (decision
    2091), what happens to the page's other unsaved changes?
    Reading: only the new order is dropped. Other changes stay on the
    page, unsaved, also a picture added or removed in that gallery.
    (from the Admin pages: features of milestone 3 run) [wallpapers]

### Signed packages

20. What does an unsigned first release (decision 2163) mean for updates
    from the admin panel?
    Reading: the server keeps accepting only signed updates, so it does
    not look for updates in the first release. An admin replaces the
    program by hand until a release is signed.
    (from the Signed packages run) [server]
21. Which key signs the APK of the first release? The owner said "For
    now, Android apps are unsigned." Android does not install an APK
    without any signature.
    Reading: there is no secret key for now. The APK keeps the public
    test key, as decision 1322 says.
    (from the Signed packages run) [mobile]

### Household mode on any device

22. Esc takes a household desktop out of full screen (decision 2188). How
    does it get back?
    Reading: F11 switches full screen on and off, and the app is full
    screen again each time it starts. Esc closes an open sheet or menu
    first, and leaves full screen only when nothing is open.
    (from decision 2188)
    [household device](design/technical/clients/household-tablet.md)

### Feedback token

23. Does the vault page still show the admins' GitHub tokens, now that
    another admin may not remove one? The owner (26 December 2026):
    "Allow replacing it."
    Reading: the page lists them, and any admin may replace one, also
    another admin's. Nobody removes one there: each admin removes their own
    on the Feedback page.
    (from decision 2219) [vault](design/technical/server/vault.md)

### Replying from the launcher

24. Does a settled notification of a chat program still offer Reply?
    Reading: no, unless it needs an answer. A reply that is being typed
    keeps its field.
    (from the review of #823) [notifications]
25. A chat program puts a new message in the place of an older one. What
    happens to the older one in Notifications?
    Reading: it is settled, and the new one stands for it. A program that
    replaces the same one again and again, such as a music player or a
    progress bar, leaves a settled notification each time.
    (from the review of #823) [notifications]

### A desktop that always listens

26. What if the computer cannot tell whether another application records?
    Reading: always listening stays off and the page says so, as when the
    lock state cannot be read.
    (from issue #619) [desktop]

### Sharing

70. The owner of a list chooses per person whether they may look or also
    change it. What may somebody do who may change it?
    Reading: add, tick, edit and remove items. The owner alone renames,
    deletes and shares the list, and switches it between a checklist and
    a note.
    (from issue #852) [identity]
71. What may somebody do with a list that was just shared with them, when
    the owner chose nothing?
    Reading: change it. The switch starts as "Can change", and so does
    sharing by voice, where the approval shows it.
    (from issue #852) [identity]
72. Somebody types in a note or an item of a list that another person
    shares, and the share ends or becomes "Can look". What happens to the
    words?
    Reading: the sheet stays, says why, and Save is off. The words can
    still be copied. They are not saved as a new note: that is only for
    a person's own notes and the household's (decision 2433).
    (from issue #852) [lists and timers]

### The folded call

29. The character still waves in a folded call, which shows only its face
    (decision 2301). What do its other tags do there, such as a hand under
    its chin or a swish of its tail?
    Reading: the same. They play as on the whole figure, also when little
    or nothing of them is in view. (from decision 2301) [reply tags]

### Removing a person

30. Bob starts a conversation on a shared device, and Ana talks on in it.
    Bob is removed while Ana gets an answer. Does the conversation close?
    Reading: yes, it closes, and the device's connection with it. Ana's
    answer is cut, and Ana starts a new conversation.
    (from the review of #848) [identity]

### Refused changes

31. "Use mine" on a countdown that is done starts a new timer (decision
    2310). Does it do so when the person had only changed the name?
    Reading: no. Then the card shows the name, with Dismiss. A new timer
    starts only for a length the person chose.
    (from decision 2310) [data]

### The advanced mode of the chat

32. The advanced line gives the exact names of the tools, and those are not
    in one style: `timers.set_timer` and `lists.add_item`, but `email_read`
    and `control_window`. Are they renamed to one style?
    Reading: not here. The line shows the names as they are. Renaming the
    tools is separate work.
    (from the review of #849) [protocol](design/technical/server/protocol.md)

### The Timers page of the admin panel

33. How does the Timers admin page say that an alarm is off, now that
    every alarm is in it by name (decisions 2316 and 2318)?
    Reading: on the alarm's own row, which is dimmed and says "Alarm,
    off". The row of a person counts only their reminders.
    (from 2. Next) [timers] [admin panel]
34. Does the access log name a person whose timer or alarm an admin sees
    by name on the Timers page (decision 2316)?
    Reading: no, only a person whose reminders are counted. Timers and
    alarms are household things, which decision 1376 does not log.
    (from the review of #855) [timers] [admin panel]

### What a household device may say

35. A person switches a household device off while it speaks one of their
    notifications in full. Does it stop at once?
    Reading: no, it finishes that sentence. Everything after it follows the
    new choice.
    (from the review of #856) [notifications]

### Large cards and new values

36. Only the newest card shows large, and a card never folds on words that
    are not saved. What when a new card comes while someone types in the
    large one?
    Reading: the card with the words stays large beside the new one. It
    folds once its field is empty or left.
    (from the review of #854) [a2ui](design/technical/a2ui.md)
37. A new value replaces what the person entered in that place. Does it
    also when the assistant gives a whole map or list in which that value
    is the same as before?
    Reading: no, what the person entered stays then. In a list this holds
    for an entry that did not change at all, such as a row with its tick.
    An entry in which something changed is replaced. A value that is named
    by itself always replaces what was entered.
    (from the review of #854) [a2ui](design/technical/a2ui.md)

### The assistant's own words, cards and time

38. A device sends its local time "when you start chatting". When exactly?
    Reading: it names its time zone each time it connects. In every turn the
    server works out the time there, and tells the model when the device is
    in another time zone than home.
    (from feedback 24 and 33) [harness core](design/technical/harness/core.md)
39. How does a household that is already set up get a time zone?
    Reading: from the first device of an admin that connects, once, while
    none is set. The Household page then asks "Taken from your device. Is
    this right?" until an admin saves it.
    (from feedback 24 and 33) [settings](design/technical/server/settings.md)
40. How does the model know that a typed answer may be longer than a spoken
    one?
    Reading: every turn says whether the answer is read aloud or shown as
    text, next to the day and the time.
    (from feedback 14) [harness core](design/technical/harness/core.md)
41. Someone says "my phone" and has two phones, or "my computer" and has
    two computers. Which one is it?
    Reading: the phone that was signed in last, as for every notification.
    For computers it is the one they talk through, and otherwise the
    assistant asks. On a household device the assistant also asks when the
    voice of that turn is not recognised.
    (from feedback 13) [notifications and
    routing](design/technical/server/notifications-and-routing.md)

### Taking turns in speech

42. Is the silence that ends a person's turn set per assistant too, as
    decision 160 said? The owner (27 December 2026): "make it configurable
    per device and per household."
    Reading: no, per household and per device only.
    (from feedback 30) [assistants](design/technical/voice/assistants.md)
43. Somebody goes on talking while the assistant thinks, and is answered
    one by one. When is the first answer spoken, and what is the next
    request?
    Reading: an answer that is ready waits until the person is done
    speaking, 30 seconds at most. What one recognised speaker said
    meanwhile is one next request, also with pauses in it. Another voice
    is a request of its own, with its own rights. The newest 8 turns are
    kept, for 2 minutes. "Stop" alone drops the request that is being
    worked on, but not what other recognised people said. What a tool
    already did stays done.
    (from feedback 11) [summoning](design/technical/voice/summoning.md)

### The launcher key and mute on the desktop

44. Can a person record their voice while the microphone is muted?
    Reading: no. Muted means that Heem hears nothing. The page says that the
    microphone is muted, with a button to unmute it.
    (from feedback 7) [desktop](design/technical/clients/desktop.md)
45. Can a household computer be muted with the shortcut?
    Reading: no. It has no tray icon and no launcher to show the mute and
    end it. A conversation there has its own Mute button.
    (from feedback 7) [desktop](design/technical/clients/desktop.md)

### The wake word, the voice match and cards

46. A voice that is not recognised is asked "Can you say that again?" once.
    How does the second try go?
    Reading: the device listens for 8 seconds, and the wake word may be
    left out. Whoever speaks then is matched, on what they say then only.
    A second miss is refused, and the next wake word starts over. While a
    question of the assistant waits, the voice is refused at once, as that
    question stays open anyway. It also holds for a phone or a tablet
    whose owner's voice is recorded.
    (from feedback 27) [summoning](design/technical/voice/summoning.md)
47. The owner lets the server keep what nearly sounded like the wake word,
    with the words. How near, how much of it, and for how long?
    Reading: a score of at most 15 hundredths below the sensitivity, and
    never below 50. Only the few words that were compared, six at most, never what was said around them, nor
    the sound. The words go after 30 days, and the score after a year,
    like the rest of the log.
    (from feedback 27) [wake word](design/technical/voice/wake-word.md)
48. The reply to a card's button is spoken when the card came from a spoken
    conversation. Where, and when not?
    Reading: on the device where the button was pressed, once the reply is
    complete. A card that such a reply shows counts as spoken too. It is
    also spoken in quiet hours and with the other sounds off, since the
    person asked for it. It never cuts in; after a minute of waiting, or
    after End, it stays text.
    (from feedback 31) [a2ui](design/technical/a2ui.md)
49. Home refuses a bug report while its page is open (decision 2148). What
    happens to the report when the person does not press Send again?
    Reading: it stays on the device and is tried again on the next
    connection, like one that waited (decision 2152). Until then the row
    says "Waiting to send" and it counts in the top bar, also while the
    page says that it was not sent. Pressing Send again replaces it.
    (from decisions 2148 and 2152) [feedback]

### Alarms and listening on the phone

49. How long does an alarm sound on a phone when nobody stops it?
    Reading: 5 minutes, as on the desktop. After that a quiet notification
    stays, with Stop and Snooze.
    (from feedback 12) [phone and tablet app](design/technical/clients/mobile.md)
50. Two alarms or timers ring on a phone at once. What does Stop do?
    Reading: they are one ring with both names, and Stop ends both. So does
    Snooze.
    (from feedback 12) [phone and tablet app](design/technical/clients/mobile.md)
51. May a phone listen during a call with Heem when its switches are off?
    Reading: yes. The person started the call, so it has the microphone
    until the call ends, also when the phone is locked meanwhile.
    (from feedback 26) [phone and tablet app](design/technical/clients/mobile.md)

### The assistant's own window

All of these are in [visual desktop](design/visual/desktop.md).

52. What does "conversation as call instead of call" mean?
    Reading: a person reads the word "conversation" everywhere on the
    desktop where it says "call" now, such as "Start a conversation". What
    it does stays the same: it is open until the person ends it.
    (from feedback 17)
53. What does closing the bar do, when closing the window folds it to the
    bar?
    Reading: it ends the conversation. The setting is about closing the
    small and the large window.
    (from feedback 16)
54. Does the launcher still get a chat bar of its own, in place of the
    search line (decision 687)?
    Reading: no. "Talk to" and "Ask" open the assistant's window, so the
    launcher needs no conversation of its own.
    (from feedback 21 and 22)
58. What does the tray's menu say about the listening?
    Reading: "Listening", "Listening is paused by Zoom" or "Listening is
    off". Off names its reason when the person did not choose it, such as
    "cannot see if the computer is locked".
    (from feedback 19)
59. What shows at login when nobody is signed in to Heem on the computer?
    Reading: the window with the set-up. Otherwise nothing shows.
    (from feedback 19)

### Live information

55. The owner chose a SearXNG that already runs on their own network. Does
    Heem install one for other households?
    Reading: no. An admin enters the address of one they run themselves.
    (from feedback 15) [live information]
56. Each admin enters the contact that MET Norway wants. Does Heem add its
    own name to it?
    Reading: no. What the admin enters is all that is sent, and the page
    asks for a name and a contact.
    (from feedback 15) [live information]
57. An admin can set a limit on searches. For how long does it count?
    Reading: for one day in the household's time zone, for everyone
    together.
    (from feedback 15) [live information]

### Pairing a removed device again

58. Another person pairs a device, the app restarts, and the voice step
    comes first. What shows while the app still waits for home?
    Reading: a loader with "Connecting to your home", for at most 15
    seconds. When home stays away the main screens open, and the voice
    step comes at the next start.
    (from decision 2402) [pairing]

### Finding home at home and away

64. A device that is connected over Tailscale comes back home. When does it
    change to the home address?
    Reading: as soon as home answers there, but not in the middle of a
    conversation or while a timer rings: then it waits for the end.
    (from decision 2396) [networking](design/technical/server/networking.md)
65. The owner wants a ticket "around the phone sensor later, so the
    conversation can continue without interruption".
    Reading: "the phone sends it later". Issue 890 asks that a
    conversation goes on when the network changes.
    (from decision 2397) [networking](design/technical/server/networking.md)

### Cards while the screen is shared

60. The owner made what a card shows a choice of four, one of them
    "Everything". What does the switch that hides the text do then, and is
    it still on after a restart?
    Reading: with "Everything" there is nothing to hide, so the switch is
    off and the tray menu has no line for it. After a restart it is as the
    person left it, so that nothing shows by surprise.
    (from decision 2379) [desktop](design/technical/clients/desktop.md)
61. With the choice "Nothing until sharing stops", does a ringing timer
    show?
    Reading: no card at all, as the choice says. Its sound still comes, and
    it is stopped in the launcher or on another device.
    (from decision 2379) [desktop](design/technical/clients/desktop.md)
62. Do the notifications in the launcher and the main window hide their
    text too while the screen is shared?
    Reading: no. The cards come by themselves; the launcher and the main
    window are opened by the person.
    (from decision 2277) [desktop](design/technical/clients/desktop.md)

### Privacy and signing in

76. Does the assistant say something when an approval for the household or
    an admin runs out with its conversation?
    Reading: no. It shows as expired in Notifications, and no turn starts
    in a conversation that is over.
    (from issue 461) [approvals]
77. The owner chose 10 codes an hour for one email address from one place,
    and 30 from everywhere. How many may one place ask for in all, and how
    many wrong invite codes may everyone together try?
    Reading: 40 codes an hour from one place, so a family behind one
    address fits, and 100 wrong invite codes an hour.
    (from issue 54) [pairing]
78. The admin panel does not get the assistants of its device (decision
    1541). What about their figures and the state of the person's voice,
    which names wake phrases?
    Reading: it gets neither. No page of the panel uses them.
    (from issue 381) [admin panel]

### A microphone or a speaker that is gone

All of these are in [desktop](design/technical/clients/desktop.md).

82. What becomes of an answer while there is no speaker?
    Reading: it passes in silence at its normal speed, and its text is in
    the chat. A speaker that comes back plays on from there. Nothing that
    was missed is said again, as it could come much later and out loud.
    (from issue 628)
83. Does a person's own computer say that its microphone is missing when it
    never had one?
    Reading: only when the person asks for one: with always listening on,
    at a push-to-talk key or in a call. With all of these off nothing shows.
    (from issue 602)

### An answer that takes too long

94. A tool took too long, and the model wants to try it again in the same
    answer. May it?
    Reading: no, also not a tool that only looks something up. It may have
    done its work, and the person has waited already. A new request may use
    it again.
    (from issue 644) [tools](design/technical/harness/tools.md)
95. Do the limits for a quiet model hold for Claude Code and Codex too?
    Reading: no, they keep their own: 5 minutes without a sign of life.
    They work through more steps before they answer.
    (from issue 644) [ai providers]

### A reply that is on its way

96. A reply was sent to the computer it is for, and that computer does not
    say that it got it. What does the launcher show?
    Reading: the line for a computer that is away, "Not sent yet", within
    about two minutes. It goes when the computer says that it is done.
    (from issue 825) [notifications and routing]
97. A person is removed while a reply of theirs waits for their computer.
    Does it still go out when they are restored?
    Reading: no. The reply is taken back at once and does not go out later.
    (from the review of #895) [notifications and routing]

### The size of the launcher

98. A person can now give the launcher another size. How small can it get,
    and how long does it keep that size?
    Reading: not smaller than 360 by 320. The list, the view with a preview
    and the settings each keep their size until the app stops.
    (from feedback 48) [visual desktop](design/visual/desktop.md)

### Listening on after an answer, on a computer

99. When the assistant on a computer stops listening, its window goes away.
    How long does it listen on after an answer, without the talk key or the
    wake word?
    Reading: until it was quiet for 30 seconds, the household's long
    silence, also after the talk key. The window goes with it. Its owner
    can turn it off on the device's page, and it needs their recorded
    voice, so that a television can be told from them. This changes
    decision 2235 for a computer.
    (from feedback 42 and 43) [summoning]

### Cloud voices and live transcription

100. "All of it for each assistant": which ElevenLabs settings has an
    assistant without a voice of its own, which speaks with the
    household's voice?
    Reading: its own too. The settings belong to the assistant, not to the
    voice. They show on its page while the voice it speaks with is one of
    ElevenLabs, and start at v4 Turbo with the company's own values.
    (from feedback 57) [text to speech]
101. "A fixed list, but explore what the models support, so we can send the
    full list." What is on it?
    Reading: every sound and mood that ElevenLabs names for a voice.
    Sounds: laugh, giggle, chuckle, snort, wheeze, sigh, breathe in,
    breathe out and clear the throat. Ways of saying: whisper, sarcastic,
    curious, excited, crying, mischievous, happy, sad, angry, annoyed,
    appalled, thoughtful and surprised. Not on it: sound effects such as a
    gunshot, accents and singing.
    (from feedback 56) [reply tags]
102. Only what is said to an assistant goes to a cloud company. Does what an
    admin says in a test on the Speech page go there too?
    Reading: in the test of speech to text it does when a cloud model is
    chosen, as a test must test the chosen model. The page says so before
    the recording starts. In the test of the wake word it never does.
    (from the review of #902) [speech to text]
107. Only what is said to an assistant goes to a cloud company, and with the
     wake word in front that is known only once the sentence is finished.
     Its answer then comes later: up to 1 second with ElevenLabs and 2 with
     Deepgram. In an open conversation it is about 0.6 seconds, and 1 to 2.
     Is that wait accepted?
     Reading: yes. Privacy comes before speed here, and an admin chooses
     the cloud.
     (from feedback 59) [speech to text]
108. Parakeet is downloaded when an admin chooses it. What happens to its
     files, 656 MB, when another model is chosen later?
     Reading: they stay on the disk, so that going back needs no second
     download. It only leaves the memory.
     (from feedback 39) [speech to text]

### Feedback reports

103. Does a report also name the version of the server?
     Reading: yes, as a fact beside the version of the app. An admin can
     remove it like every other fact.
     (from feedback 45) [feedback]
104. The pictures of a report go to a branch of the feedback repository, as
     in the project Soap Tank. How exactly?
     Reading: as there. The issue is made first. Then its pictures go to
     the branch `attachments`, in a folder with the number of the issue,
     and the issue shows them. They go only while GitHub says that the
     repository is private: its owner and everyone they invited can see
     them then. When it fails the issue stays and says so, and an admin
     can try again. The token needs the right to write issues and the
     right to write contents.
     (from feedback 38) [feedback]

### A touch on a notification, on a phone

105. A touch on the notification of a report opens the admin panel. What
     does a touch on any other notification do?
     Reading: it opens Heem. Before, it did nothing.
     (from feedback 52) [mobile]

### The request list

106. Does the request list show the words of a person who was removed?
     Reading: no, not while they are removed. A restore brings them back.
     (from the review of #914) [web admin]

### The areas in the launcher, and a window for the settings

All of these are in [visual desktop](design/visual/desktop.md).

107. "Actions there should be multiple": which actions does each area get in
    the launcher?
    Reading: a list and "New" for Chat, Lists and Timers ("Chats", "New
    chat", "Lists", "New list"), and one action per list and per recent
    chat, such as "Wish list", found by its name in the search.
    (from feedback 46)
108. "Overview should show you the initial launcher page". What becomes of
    what only the Overview page of the main window has: reports to review
    and changes that were refused?
    Reading: they move to "Notifications", which holds everything that
    waits for the person. (from feedback 46)
109. What does a chat that is opened again show of its cards?
    Reading: its words, and only the cards of this run of the app. Cards are
    not kept with a chat. (from feedback 46)
110. Does the main window go away too where the desktop shows no cards of
    Heem, such as GNOME on Wayland without the extension?
    Reading: no. It stays there with the areas and the cards, until the
    extension runs: the cards would show nowhere. (from feedback 46)
111. How does a person change the four chips without the main window?
    Reading: in the launcher: "Change the four chips", or Edit in the sheet
    of all areas. A list can be one of them. (from feedback 46)

### Cards and the figure

112. How does the figure move while it listens?
     Reading: as while it is idle, on top of leaning in: a small shift of
     weight, and its wings or gills go on. Muted, it still stands still.
     (from feedback 64) [figure animation]
113. What goes along with the next words from a card that was not sent?
     Reading: all the card holds at that moment, for as long as it is open
     and the conversation is the same. A card with a password field sends
     nothing before its button is pressed. (from feedback 66) [a2ui]

### Usage limits

130. "Configurable I think": what of the warnings about usage limits is set
     by an admin?
     Reading: from which percentage a limit is near, 80 at first. A limit
     that is reached always tells.
     (from feedback 70)
     [usage limits](design/technical/server/usage-limits.md)

### The digest email

All of these are in [the digest email](design/technical/server/digest-email.md).

131. "I think hourly should stop during the night. (Configurable) for
     everyone": who sets the night?
     Reading: an admin, once for the whole household. A person's own quiet
     hours hold the hourly digest back too. (from feedback 53)
132. What does the digest say of a mailbox whose notifications show the
     least?
     Reading: only how many new emails there are, as its owner chose.
     (from feedback 53)
133. What does the digest say of notifications forwarded from an
     application on a computer, such as a chat program?
     Reading: only how many there are and from which application, as those
     words stay in the house. (from feedback 53)

### Signing in with Google

134. "Also another account": whom does a Google account sign in that nobody
     linked?
     Reading: the person with the same address, but only for an address that
     Google itself hands out (Gmail, or a company with its mail at Google).
     Any other account is linked first.
     (from feedback 54)
     [Google sign-in](design/technical/server/google-sign-in.md)
135. What does a person see in the apps to link a Google account?
     Reading: nothing at first. It is on their own page in the admin panel,
     which every member can open.
     (from feedback 54)
     [Google sign-in](design/technical/server/google-sign-in.md)

### Updates of the desktop client

136. How does a household computer update itself? It has no launcher.
     Reading: not in this version. It does not look for updates, and an
     admin installs the new package by hand.
     (from the updates of the desktop client) [desktop updates]
137. What does Enter in the search line do on the update screen?
     Reading: it is the button "Upgrade". While the home server is older it
     does nothing, so that "Upgrade anyway" is always pressed on purpose.
     (from the updates of the desktop client) [desktop updates]

### The web app

141. "Somewhere in the menu panel. Doesn't need to be first in the list":
     where in the menu of the admin panel is "Open web app"?
     Reading: a button at the foot of the menu, above "Report a bug or
     idea", as in the picture. It stays in sight while the list scrolls.
     (from decision 2612) [admin panel]
142. An alarm was set for another device, such as an Android phone. Do the
     person's closed web apps get the notification for it too?
     Reading: no, only for one that was set for a web app. The other device
     rings by itself.
     (from decision 2635) [timers]
143. A person set up the web app at the household's address and at the
     Tailscale address on one phone. Which one notifies?
     Reading: each one where it was switched on. The page advises to switch
     it on in one of them.
     (from decision 2630) [web app]
144. A notification was settled on another device while the web app is
     closed. Does it go away?
     Reading: only when the page opens, since a browser does not let a closed
     page do something unseen.
     (from decision 2630) [web app]
145. When does the server count a web app as closed?
     Reading: when it is not connected, or did not confirm within 10 seconds.
     It cannot tell a closed page from one that is open without home. That
     page may ring by itself and get the notification too.
     (from decision 2630) [notifications and routing]
170. A person touches the browser's notification of a report while a call
     runs, or while words wait in Chat. Does its review open?
     Reading: no, only the Overview. The browser would put the admin panel in
     the place of Heem, and the call or the words would be lost.
     (from decision 2709) [web app]
191. A ring covers the whole screen of a personal page (decision 2766), and a
     card says that one was missed (decision 2768). What shows on a personal
     page while the browser makes no sound yet?
     Reading: the whole screen, with "Touch the screen to hear it". Once it is
     missed the card takes its place, so the page can be used again.
     (from decisions 2766 and 2768) [web app]
192. A web app wakes up from a sleep, and an alarm was due meanwhile. Does it
     ring at once?
     Reading: no. It may have rung on another device, so the page first asks
     home. Without a connection it waits 15 seconds, and never longer than a
     minute.
     (from the reviews of slice 12) [web app]
202. Home stays on the older version. How does a browser with the newer page
     work with it again?
     Reading: a personal one is reset, and then loads the older page from
     home. For a household page the data of this website is removed in the
     settings of the browser. Changes that waited are lost both times.
     (from slice 13) [web app]

### The kitchen module

230. "Leave reviews for myself in the past" (dictated): what is a review?
     Reading: a text with a date that a person writes after cooking, to read
     back the next time.
     (from the request for a kitchen module) [kitchen]
231. A recipe is stored without a question when cooking starts. When does
     the question about the picture come?
     Reading: at that same moment, and cooking does not wait for the answer.
     (from decision 2839) [kitchen]
232. Who may change the equipment?
     Reading: it is a household thing, so the rule for all of those holds:
     members and guests may. Its page in the admin panel is open to every
     member, as an exception to the rule that a member sees no feature
     pages there.
     (from decision 2841) [equipment]
235. "Skip these websites for now", about websites that block AI: does that
     hold for a link that a person gives too?
     Reading: yes. Heem says that the site blocks AI readers, and asks to
     paste the text of the recipe.
     (from decision 2847) [recipe sources]
240. "Just the recipes, nothing below it", about what can be private: what
     does that mean for the ratings, reviews and notes?
     Reading: they follow their recipe, and have no switch of their own.
     (from decision 2850) [kitchen]
241. What does a guest, or a voice that is not recognised, get to do in the
     kitchen?
     Reading: the rule for all household things holds: they may read and
     change the recipes and the pantry. They see no private recipe, and add
     no rating, review, note or photo, since those carry a person's name.
     What they change shows "a guest" in the history. The warning label and
     the filter work for them too, without saying who has which allergy. For
     them the filter always takes the whole household: choosing who is at
     the table would show who has it.
     (from the review of #1034) [kitchen]
242. "Most fields to be optional", about equipment: which one has to be
     filled in?
     Reading: only the name. Without a kind, a piece is not matched to
     recipes, and the assistant asks for it once.
     (from decision 2855) [equipment]
243. What goes into the file of a recipe that is sent to somebody?
     Reading: only what is needed to cook it: the title and the recipe's own
     photo, servings and time, the ingredients with their amounts, the steps
     with their photos, the kinds of equipment ("smoker", never our own
     piece), the allergens in the recipe (never who is allergic), and the
     source with its link and licence. The person's own reviews, with their
     photos, and the notes go along only when they choose that. Heem adds no
     names, and shows the file before it is sent, since a text or a photo
     may show something private.
     (from decision 2857) [kitchen]
244. Who may make that file?
     Reading: every member, for a recipe of the household. The file of a
     private recipe is made only for its maker, on a device of their own. A
     guest, or a voice that is not recognised, makes none.
     (from decision 2857) [kitchen]
245. Who may take a photo off a step, and what happens when a step is
     removed?
     Reading: every member may, as with any change to the recipe. A removed
     step takes its photos along. Both stay in the history, and come back
     when the older version is put back.
     (from decision 2856) [kitchen]
246. The owner answered the proposal for the recipe sources with two changes:
     saving is always possible, and more services. Is the rest agreed?
     Reading: yes, how the sources are searched and how a page is read.
     (from decision 2853) [recipe sources]

### The third feedback

These belong to [the plan for the third feedback](feedback-plan.md).

217. Which emails are "new or recent"?
     Reading: those of the past 24 hours, read or not.
     (from feedback 76) [email]
218. A device may share its exact place once that is turned on. When does it
     send it, and does the weather service get the exact place too?
     Reading: only when a question needs it, and it is not kept. The weather
     service gets it rounded to about a kilometre, as it does for a town.
     (from decision 2820) [harness core]
219. How does a person take a line of the chat out of their report?
     Reading: a card shows the lines that go along, and each can be taken
     out until an admin sends the report. On a device without a screen they
     say so, and then no line goes along.
     (from decision 2814) [feedback]

### Your own assistant: figures and voices

261. "For me personally, I would create the figures using LLMs." Where does
     that happen?
     Reading: outside Heem, by an agent such as Claude Code with Blender, with
     the kit. Heem itself does not make figures.
     (from the start of this thread) [figure format]
262. "Both contain their own kind of provider settings." ElevenLabs talks and
     listens with one key. Where is it given?
     Reading: on either page. It is the same key, and both pages show it as set
     up.
     (from the start of this thread) [voice cloning]
263. "I can just upload a bunch of voice samples and go from there." What
     happens with more than the companies can use?
     Reading: the first three minutes are used, in the order of the list, and
     the page shows what is left out. The clearest file belongs on top.
     (from decision 2889) [voice cloning]
264. "A kind of Animal Crossing style cook." What is it, and who gets it?
     Reading: an animal of our own design in that style, not a character of
     the game. It is added to the owner's household as a figure file. Whether
     it also comes with Heem is decided with the kitchen.
     (from decision 2899) [assistant visuals]

## 1. Now

### Feedback reports

1. The feedback repository is private now, so only its owner and people
   they let in can create issues there. A token with `public_repo` cannot.
   The owner thinks of a relay server that creates the issues, so that a
   household needs no GitHub token. Does it come, where does it run, and
   how does it keep out spam?
   (from the review of #903) [feedback]

## 2. Next

### Summoning

1. A reminder that an approval waits comes after 30 seconds of silence
   (`approval_reminder_on_silence`). A spoken conversation closes after
   the same 30 seconds, so there the reminder has no conversation left to
   come in, unless the household's silence is longer. Does it come
   earlier in a spoken conversation, or is the notification enough?
   [summoning] [approvals]

### The third feedback

Each is asked in its thread of [the plan](feedback-plan.md#the-threads).

221. Which pages of the admin panel get a count in the menu, besides
     Feedback? Asked with a picture.
     (from feedback 91) [admin panel]
222. Which Parakeet models can an admin choose from? It is first checked
     which ones can be run.
     (from feedback 85) [speech to text]
223. What else may a device share, such as its battery or the open
     application, and what is meant by "show the time as well"?
     (from feedback 84) [harness core]

### Described screens

### Clients

4. Which component is the assistant's card on top of the Overview? The
   phone design and the components page show it, but no component is
   named for it. The screens package draws it with a notification row for
   now. [mobile] [components]
   Feedback (owner, 2026-12-09): keep the notification row for now; a
   component thread designs the card.

### Speech

### The harness

## 3. Later

### Data and settings

6. Sealed data and a password manager, after the first release: data
    only a person's own devices can read, with a recovery sheet and a
    recovery copy. The earlier answers on this are decisions 122 to 139.
    [vault]
7. Where does an archived conversation show, and how long after it is
    archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

8. Which default strictness replaces the interim one after a test in a
    real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
9. Which default wake word sensitivity replaces the interim one after a
    test in a real room? Until then it is 0.8. Set during the build, after
    that test. [wake word]
11. In the package "Cloud speech": which address is the ElevenLabs
    referral link, and where is it kept? No document gives the address.
    Feedback (19 December 2026): the owner has no referral address yet.
    The two pull requests (#565, #566) link to the plain ElevenLabs
    website until the owner gives the address.
    [licensing]

### The harness and memory

12. After the first release: may an assistant search a person's past
    conversations, and is a short summary of each kept for that? The text
    itself is kept already. [harness memory]
13. "Remember that I ..." goes to the page About you now. Are the list
    entries that were kept that way before moved there? [harness memory]
14. Is there a memory of the household, who may add to it, and may guests
    hear it? [harness memory]
15. Does an assistant say when it uses something it remembered, such as
    "you told me last week"? Is there a switch to turn memory off for a
    person? [harness memory]
16. After the first release: may a household install outside tool
    servers at all, and is it enough that only an admin may? [harness
    tools]
17. May a person have an answer remembered ("always allow this"), and for
    which risks? [harness tools]
18. After the first release: may a household add skills, and who may: an
    admin only, or a person for their own assistant? [harness skills]
19. Skills with scripts: are they wanted at all, given that they need a
    closed place to run and an admin's approval for each? [harness
    skills]
20. After the first release: is a fast model put in front of a slow one,
    so that a subscription can be used for speech without waiting for it?
    This would change decision 80, since an assistant would use two
    providers. [harness voice]
21. Is there a limit to what one person, or one piece of background work,
    may use of the AI in a day, and who sets it? [harness voice]
22. What happens when a spoken vendor turn (a turn that Claude Code or
    Codex runs for the assistant) is cut short? Our store keeps only
    what was heard; the vendor keeps the whole answer. Options: (a)
    nothing in part 8 of "Claude Code and Codex"; (b) the next turn's
    input starts with a note of what was heard.
    Suggested answer: (a) now, (b) when spoken vendor turns are built.
    Waits for spoken vendor turns. [harness backends], [harness voice]

### Clients

23. Which of the three container routes brings Spotify to the media
    player after the first release: Soloist, the desktop client, or
    go-librespot? The user adds the client; Heem ships only its own
    side. See [media sources](design/technical/media-sources.md#spotify).
    [a2ui]
24. What does the Timeline row of a waiting change say? [visual phone]

### Described screens, tokens and the repository

25. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
26. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
27. How does the core wait, for a time-out or the next ping, without a
    clock of its own: with a timer the platform provides, or with a tick
    the platform calls? [repository]
28. After the first release: where does the private release key live, and
    who signs? Feedback (25 December 2026): "For the first release it's
    okay to not sign it." [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

None at the moment.

## 5. To research

These need investigation. An agent researches the question and records
what it finds. Where the findings point to a choice, the choice is put to
the owner as a suggested answer. The choice goes into the design when
the owner agrees. The questions below are grouped by area.

This work is done in separate threads, after the planning pull request is
merged. It is not started from the planning thread.

The owner starts the research threads, each in a thread of its own, by
area. Each does its research and raises a pull request. Findings that
need no choice go into the design, and the owner agrees to or corrects
them in that pull request. A choice goes into this list as a suggested
answer, and into the design once the owner approves it. Both happen
before the pull request is merged.

Research is kept as small as possible. It is done online, from
documentation and other projects. A small prototype is made only when a
question cannot be settled otherwise. The aim is a quick first working
product, not a complete study.

### Data and settings

29. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

30. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

31. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
32. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
33. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Clients

236. Can an iPhone share to the assistant through Apple's Shortcuts app?
     It looks possible on paper, and has to be tried on an iPhone: how the
     shortcut proves who the person is, with a secret that can be
     withdrawn; whether it accepts the household's own certificate; and
     whether a later answer comes back as a notification. If it does not
     work, sharing is left out there (decision 2848). For the thread about
     sharing. [web app]

### Described screens, tokens and the repository

34. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? The cards are built, and
    were tried with recorded replies only. It is still to be tried with a
    real model. The table `request_timeline_screens` then gives the
    number of rounds. [a2ui]
35. Do passkeys work with the server's own certificate? They need a secure
    page and a domain name in the browser. The owner does not want this
    worked out now. [repository]
36. What does the renderer cost in time against plain React? It is built,
    and this is not measured yet. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

37. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound

38. How does a sheet close: which duration and which easing? The approved
    sheet page says it shrinks back into what opened it, and with reduced
    motion only fades, but gives no duration or easing for closing. The
    motion page lists Slow (420 ms) for a sheet and says sheets end with
    the light overshoot, without saying if closing is meant. Built for
    now: the Slow duration with the standard easing, no overshoot,
    shrinking back into its origin; only a fade with reduced motion.
    Drawn on [the sheet page](design/visual/components/composed/sheet.html).
    [components], [motion]

### Tokens and components

39. Should a bar over text be more solid where glass cannot be blurred?
    Drawn: the usual flat glass, through which the settings under the bar
    show faintly. Note: the tab bar page says without blur the bar is
    "flat, almost solid glass", but its style sets a solid ground. Built
    for now: the solid ground, as drawn. Which holds? Drawn on [the tab
    bar page](design/visual/components/composed/tab-bar.html).
    [components]

### Assistant visuals


### The clients


### The mockups

[figure format]: design/technical/figure/figure-format.md
[voice cloning]: design/technical/voice/voice-cloning.md
[identity]: design/technical/server/identity-and-sharing.md
[assistants]: design/technical/voice/assistants.md
[summoning]: design/technical/voice/summoning.md
[wake word]: design/technical/voice/wake-word.md
[speaker identification]: design/technical/voice/speaker-identification.md
[notifications]: design/technical/server/notifications-and-routing.md
[notifications and routing]: design/technical/server/notifications-and-routing.md
[lists and timers]: design/visual/lists-and-timers.md
[described screens]: design/technical/a2ui.md
[ai providers]: design/technical/server/ai-providers.md
[modules]: design/technical/modules/README.md
[bridge]: design/technical/clients/bridge.md
[clients]: design/technical/clients/README.md
[desktop]: design/technical/clients/desktop.md
[desktop updates]: design/technical/clients/desktop-updates.md
[mobile]: design/technical/clients/mobile.md
[admin panel]: design/technical/clients/web-admin.md
[web admin]: design/technical/clients/web-admin.md
[web app]: design/technical/clients/web-voice.md
[feedback]: design/technical/server/feedback.md
[kick-off]: implementation-kickoff.md
[licensing]: design/technical/licensing-and-hardware.md
[email]: design/technical/server/email.md
[clipboard]: design/technical/server/clipboard.md
[lists]: design/technical/server/lists.md
[vault]: design/technical/server/vault.md
[timers]: design/technical/server/timers.md
[data]: design/technical/server/data-and-sync.md
[a2ui]: design/technical/a2ui.md
[server]: design/technical/server/README.md
[networking]: design/technical/server/networking.md
[protocol]: design/technical/server/protocol.md
[pairing]: design/technical/server/pairing.md
[voice]: design/technical/voice/README.md
[reply tags]: design/technical/voice/reply-tags.md
[speech to text]: design/technical/voice/speech-to-text.md
[repository]: design/technical/repository.md
[technical]: design/technical/README.md
[text to speech]: design/technical/voice/text-to-speech.md
[settings]: design/technical/server/settings.md
[wallpapers]: design/technical/server/wallpapers.md
[live information]: design/technical/modules/live-information.md
[kitchen]: design/technical/modules/kitchen.md
[recipe sources]: design/technical/modules/recipe-sources.md
[equipment]: design/technical/server/equipment.md
[approvals]: design/technical/server/approvals.md
[glance bars]: design/technical/server/glance-bars.md
[character]: design/technical/voice/character.md
[character control]: design/technical/voice/character-control.md
[figure framework]: design/technical/figure/README.md
[figure data]: design/technical/figure/figure-data.md
[figure animation]: design/technical/figure/animation.md
[figure rendering]: design/technical/figure/rendering.md
[figure standards]: design/technical/figure/standards.md
[household tablet]: design/technical/clients/household-tablet.md
[design tokens]: design/technical/design-tokens.md
[plan]: implementation-plan.md
[packages]: implementation-packages.md
[visual]: design/visual/README.md
[visual identity]: design/visual/identity.md
[glass]: design/visual/glass.md
[colour]: design/visual/colour.md
[typography]: design/visual/typography.md
[shape]: design/visual/shape-and-spacing.md
[motion]: design/visual/motion.md
[assistant visuals]: design/visual/assistant-visuals.md
[tokens]: design/visual/tokens.md
[components]: design/visual/components.md
[mockups]: design/visual/mockups/README.md
[visual desktop]: design/visual/desktop.md
[visual phone]: design/visual/phone.md
[visual tablet]: design/visual/tablet.md
[visual lists and timers]: design/visual/lists-and-timers.md
[visual admin panel]: design/visual/admin-panel.md
[visual voice enrolment]: design/visual/voice-enrolment.md
[talking screens]: design/visual/talking-screens.md
[harness]: design/technical/harness/README.md
[harness core]: design/technical/harness/core.md
[harness backends]: design/technical/harness/backends.md
[harness tools]: design/technical/harness/tools.md
[harness skills]: design/technical/harness/skills.md
[harness memory]: design/technical/harness/memory.md
[harness voice]: design/technical/harness/voice.md
[harness research]: design/technical/harness/research.md
