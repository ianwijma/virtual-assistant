# Summoning

The process that decides whether an assistant answers, for whom, and on
which device. Part of [the voice design](README.md).

Status: draft. This is designed fresh. The earlier voice assistant's rules
are not copied.

## Design

Summoning is one explicit state machine on the server:

1. **The wake word is detected.** See [wake-word.md](wake-word.md).
2. **The speaker is identified** against enrolled voices. See
   [speaker-identification.md](speaker-identification.md).
3. **Permissions are resolved.** The assistant acts as that person. An
   unrecognised voice carries on as a guest, at guest level, with a
   Guest chip, unless guests are not allowed on that device or in the
   household. Both switches count: an unrecognised voice carries on as a
   guest only when the assistant is a guest assistant and guests are
   allowed on the device and in the household. Any other assistant gives
   a short refusal, such as "Sorry, I don't recognise your voice", and
   does nothing. The refusal is how it works for now: a voice can go
   unrecognised for innocent reasons, such as distance or a mask, so
   this will be looked at again. A wrong match is reported, not
   corrected, and the conversation then carries on as a guest. See
   [speaker identification](speaker-identification.md).
4. **One device answers.** If several devices heard the wake word, exactly
   one responds: the one that heard it loudest and clearest, which is
   usually the one the person is nearest to. The choice is one replaceable
   step, so that a weighting per device can be added later, for a device
   that hears well from a corner. The wake word gives only a score for how
   well it was heard, so the device with the highest score answers; on a
   tie, the one that heard it first.

A voice that is not matched with enough certainty counts as unrecognised.
There is no in-between level and no fallback such as a PIN. If this goes
wrong too often, speaker identification itself is improved.

Three words work without the wake word, each only in its own situation:

| Word | When |
|---|---|
| "Stop" | While a timer or an alarm rings on that device |
| "Stop" | While the assistant is speaking |
| "Snooze" | While an alarm rings on that device |

A follow-up without the wake word is possible only when the assistant's
reply asked for it, just after a household device has spoken a
notification, or in a "Continuous" conversation. See
[reply tags](reply-tags.md) and
[how a conversation closes](#how-a-conversation-closes).

Every decision to wake or to ignore is logged with its reason, stored in a
table in the server's database, and shown in the [admin panel](../clients/web-admin.md).

Any client can be typed to. In a signed-in personal session, typing
skips steps 1 and 2, because the owner is known. Who types on a household
device is a guest, unless the device recognises them, and the server's
permission check applies guest permissions. A browser that is not set up
reaches no assistant (decision 2583). See [the web
app](../clients/web-voice.md).

## Why it is designed this way

In the earlier voice assistant it is hard to tell why an assistant did or
did not answer. A survey of its code found the causes:

- there is no wake-word detector; a wake is a match on transcribed text;
- the decision is spread over about nine places and four layers of
  settings;
- windows in which no wake word is needed open implicitly and stack up;
- nothing is recorded when an utterance is ignored;
- nothing arbitrates when several devices hear the same phrase.

See [the reference](../../../reference/existing-voice-assistant.md).

This leads to four rules:

- **One place decides.** The state machine is the only thing that starts
  or ends listening.
- **Every transition is recorded,** including the reason an utterance was
  ignored.
- **Windows are explicit.** If a follow-up needs no wake word, that is a
  named state with a visible end.
- **Settings stay shallow.** The effective behaviour of a device can be
  shown on one screen.

## The states

Each device that can listen is in exactly one state. The server holds
the state and is the only thing that changes it.

| State | What happens | Leaves when |
|---|---|---|
| Idle | The device listens only for wake words | A wake word is heard |
| Choosing a device | The server waits a short moment, about 200 ms, for other devices that heard the same wake word, and picks the one that heard it best | A device is picked; the others go back to idle |
| Refusing | After listening, a non-guest assistant tells an unrecognised voice it cannot help | The refusal has been spoken |
| Listening | The request is turned into text. At the same time the voice is compared with enrolled voices, using the wake word and the request together, so that identifying does not delay the answer. | The person stops talking, or says nothing for 8 seconds after a lone wake word (a setting of the assistant), which is logged as a false wake. The same time ends Listening after talking over the answer with nothing said. A closed connection ends any state in Idle |
| Thinking | The AI provider works and may call tools | An answer is ready, or it fails |
| Speaking | The answer is spoken and any screen is shown | It finishes, or the person says "stop" or talks over it |
| Follow-up | The device listens without the wake word: for a short time after "keep listening", when anyone may answer with the permissions of the person who started, or until the long silence in a "Continuous" conversation, when each voice has its own permissions | Someone speaks, or the time runs out |
| Ringing | A timer or an alarm rings; only "stop" and "snooze" are heard | It is stopped or snoozed |

```text
Idle -> Choosing a device -> Listening and identifying -> Thinking -> Speaking -> Idle
                                       |                                 |
                                       v                                 v
                                   Refusing -> Idle                  Follow-up -> Listening
                                                                         |
                                                                         v
                                                                        Idle
```

- **Follow-up** is entered after a reply with the "keep listening" tag,
  after a household device has spoken a notification, and after every
  turn of a "Continuous" conversation.
- **The speaker may be known only after the request ends.** The request
  goes on to Thinking at once. An answer that is ready waits until the
  speaker is known, and an unrecognised voice that may not carry on as a
  guest is refused, also from Thinking. If no result comes within 2
  seconds, the voice counts as unrecognised. The time is a setting for
  the whole home, 2 seconds by default, and a device can have its own
  value that overrides the home's.
- **Typing** enters at Thinking. In a signed-in personal session the
  owner is known; a guest who types stays a guest.
- **The steps are separate parts.** Each can be changed, replaced or
  reordered without rewriting the others, so the pipeline can be tuned.
- **A conversation** is the chain of turns that follow each other. Its
  context is kept while the conversation is open, see
  [assistants](assistants.md).
- **Every change of state is logged,** with the device, the assistant,
  the person if known, and the reason. A wake that ends in Listening with
  nothing said is logged as a false wake. The count per device, against
  the target of less than one a day, is worked out from this summoning
  log (see [wake word](wake-word.md#measuring-wakes)). A follow-up
  window that ends with nothing said, after a request that succeeded, in
  silence or after sound that held no words, is not a false wake. It is
  logged as "follow_up_timed_out" and is not counted. A wake that the
  person cancels is recorded as a false wake in the summoning log, once
  the summoning design has a cancel event.
- **The rows of the summoning log are kept for 1 year.**
- **Nothing is stored about speech without a wake word** on an idle
  device, also not when the word is "stop" or "snooze". The one exception
  is what nearly sounded like a wake word, see
  [why it did not react](wake-word.md#why-it-did-not-react).
- **A device that is not picked** logs "another device answered".
- **Talking over the assistant** stops the answer and starts a new turn.
  That turn keeps the permissions of the person who started, as in a
  follow-up. When the wake word is in the words, the voice is matched
  again, as after any wake word, and speaks for itself only (decision
  2298). This does not hold in a call or with the push-to-talk key, where
  the wake word has no part.

## How a conversation closes

- **A call started with a button (`call.start`) stays open until the
  person ends it,** with End or with a goodbye. After a goodbye, which the
  assistant answers with the `[[end]]` tag, the farewell is spoken to the
  end and then the call closes (decision 2812). For the whole call the
  assistant listens without a wake word. The setting below does not apply
  to it: silence does not end a button call. See
  [assistants](assistants.md).
- **A conversation started by the wake word ends** by a spoken end
  ("goodbye", which the assistant answers with the `[[end]]` tag), by a
  long silence with no reply, or with an End button where the device has
  one.
- **"Stop" said over an answer cuts only the answer.** Said while the
  device listens without the wake word, it ends the conversation
  (decision 2223).
- **The long silence is a setting per household,** with an override per
  device, which overrides the household's value. Its default length is
  30 seconds, and it can be 5 seconds to 5 minutes (decision 2238). Its key is
  `conversation_silence_seconds`, and the value of a device is set on the
  device's page in the admin panel. A pressed card, and an answer that is
  still worked on, are no silence. A voice that is refused does not start
  the silence again. Nothing closes while somebody is speaking. Speech
  without a pause is taken as a request after two minutes. Silence
  while muted does not count: it starts again at the unmute, and the mute
  ends with the conversation.
- **How it goes on after an answer is a setting per household,** with an
  override per device. Its key is `conversation_mode`. It applies to
  conversations started by the wake word only.
  - **"The assistant decides", the default:** the wake word is needed to
    speak again, unless the reply carries the keep-listening tag,
    `[[listen]]` (see [reply
    tags](reply-tags.md#follow-up-without-the-wake-word)), as for a
    knock-knock joke. The conversation itself stays open until the long
    silence: the answer and its cards stay on the screen, and the
    assistant remembers what was said (decision 2221).
  - **"Continuous":** it listens on without the wake word until a long
    silence or a spoken end. Anyone in the room may speak.
- **A person can ask for one conversation that listens on.** On "let's
  have a conversation" the assistant answers with the `[[converse]]` tag.
  That conversation then goes on as in "Continuous" until it closes,
  whatever is set (decision 2251). On a personal phone or computer this
  works once the owner has recorded their voice, also with "Continuous"
  off. Voices count then as in "Continuous", below: on a personal device
  that is unlocked every voice is its owner's. The tag is not taken in a
  conversation that holds text from outside the house, such as an email:
  that text could ask for it.
- **In "Continuous" every new voice is matched again.** It speaks with
  its own permissions, an unknown voice is a guest under the usual rules,
  and nothing of the person before is kept. A reported wrong match holds
  until the conversation closes.
- **A question of the assistant in "Continuous" (`[[listen]]`)** depends
  on who started the conversation (decision 2236). When the person who is
  asked also started it, whoever answers has their permissions, also a
  visitor: a visitor's "yes" to "Shall I read your next email?" reads it.
  When somebody else started it, the voice is matched again. The same
  holds for talking over an answer. In a conversation that holds text
  from outside the house the tag is no question: the voice is matched, but
  not on an unlocked personal device, where every voice is the owner's.
- **Three turns in a row from voices nobody recognises end a "Continuous"
  conversation** (decision 2237), so a television cannot keep it open. A
  recognised voice starts the count again. An answer to a question counts
  as the voice it is.
- **A personal phone or tablet is "Continuous" only when its owner turns
  it on there** (decision 2235). A personal device never follows the
  household, and an admin cannot turn it on for somebody else. It works
  only once the owner has recorded their voice. While the device is
  unlocked every voice has the owner's permissions (decision 2587), and
  three turns in a row that do not sound like them end the conversation, as
  on a computer. While it is locked every voice that speaks without the wake
  word is matched: the owner has their permissions, and any other voice,
  also of another member, is a guest under the usual rules. How the turn
  began decides this, not the setting as it is by then. With the held key
  and in a call the voice is taken as the owner's. A personal web
  app is "Continuous" in the same way as an unlocked phone (decision 2593).
  Turning it off, or removing the voice, ends the listening within a
  second.
- **(reading) A person's own computer is "Continuous" until its owner
  turns it off there.** After each answer it listens on until the long
  silence, 30 seconds by default, also when the talk key started the
  conversation. It needs the owner's recorded voice too: every voice is
  taken as theirs (decision 2441), and three turns in a row that do not
  sound like them end the conversation, so a television does not keep it
  going. A tap of the talk key with nothing said ends the listening, and
  "stop" over an answer ends the conversation there, so the microphone does
  not open again.
- **When the assistant on a computer stops listening, its window goes
  away** (decision 2442). This holds for the bar that came by itself. A
  window that the person opened stays. See
  [desktop](../clients/desktop.md#the-assistants-window).
- **A wake word goes first, also while the device listens on.** The device
  joins the choosing round, so another device that heard it better
  answers, and another assistant can be called.
- **A request with the push-to-talk key listens on only on a person's own
  computer,** which opens its microphone again. Elsewhere the microphone
  closes with the key.
- **A typed conversation stops two minutes after its last message**
  (decision 2220). The two settings do not apply to it. Typing in a
  conversation that was started by voice keeps it going in the same way,
  except when somebody else spoke in it: then it closes with the voice.
- **The server holds the state,** as it holds every state.
- **The device is told every close with `voice.closed`** and goes back to
  its idle screen. This is also sent after a wake word with nothing said,
  and after a refusal. The next request starts a new conversation. A
  question to approve that is still unanswered stays in Notifications.
  See [notifications and routing](../server/notifications-and-routing.md).
- **There is no close-time setting, no winding-down state and no
  two-minute memory after a close.** They were made for a
  conversation that closes after a fixed time of silence.

## Talking while the assistant thinks

- **It is heard, and answered one by one.** The request being worked on
  is answered first. What was said meanwhile is the next request, with no
  wake word, as when the person talks over the answer.
- **Every voice speaks for itself.** What was said meanwhile can be
  anybody's, so each turn of speech is matched and gets the rights of its
  own speaker, never those of the person before it. A voice nobody
  recognises is a guest or is refused, as the settings say. After three
  such turns in a row the conversation closes, so a television does not
  keep it going. A call does not close by it. In a call of one known
  person, and on a personal device that is unlocked, it is the owner's.
- **(reading)** An answer that is ready waits until the person is done
  speaking, 30 seconds at most. When the microphone goes quiet it waits 2
  seconds.
- **(reading)** Turns of one recognised speaker that follow each other are
  one next request, also with pauses in it. Other turns are requests of
  their own, in order. When somebody also talks over the answer, those
  words come after them.
- **(reading)** The newest 8 turns are kept, for 2 minutes. The timeline
  of the request says when one was dropped.
- **(reading)** "Stop" alone drops the request. Anybody may say it, as
  over a spoken answer. It drops what was said since too, but not what
  other recognised people said: that is asked next. What a tool already
  did stays done.
- **Where speech came from is noted when it begins:** in which call, and
  how many voices were refused before it. Its rights follow from that and
  from its own sound only, also when it is answered much later. Words from
  before a call are matched in the call too.
- A held push-to-talk key still replaces the request being worked on
  (decision 1983), and what was said since. A sentence that is being said
  when the key goes down ends there and is no part of the hold. Only when
  it is the same recognised voice as the hold's are the two one request,
  with the rights of that voice.
- What was said before a voice was refused needs the wake word in it, also
  where the conversation listens on. Not in a call.

## Sounds of a conversation

Our own tones in a conversation, such as the one when an assistant
starts to listen, are off unless a person switches them on, for a
device. Every other sound, such as a timer ending, is on unless
switched off. The screen shows what happens, so the tones are not needed
to follow it. The tones are bundled with the client. See
[design tokens](../design-tokens.md). The assistant's spoken voice is
not one of these tones.

## Ways to start talking on a desktop

A desktop offers several ways, and a person uses whichever suits:

| Way | How |
|---|---|
| Wake word | As on any device |
| A shortcut or a launcher action | Wakes the assistant and makes it listen, with no wake word |
| Listening always | The desktop listens while the person works, and the assistant answers when it is spoken to. A person switches it on |
| Typing | In the launcher |

A shortcut also mutes the microphone for the assistant.

- **Push-to-talk with the global shortcut is the default way to start on
  a desktop.** No keys are set for it at first; a person chooses them in
  the settings of the desktop client. Always listening is switched on by the person.
- **Push-to-talk makes the server listen without the wake word.** The
  desktop opens the microphone while the key is held and sends a
  "push-to-talk pressed / released" voice message with the frames. The
  server listens from the press and ends the request at the release
  (decision 1621). The microphone closes at release, and opens again when
  the server [listens on after the answer](#how-a-conversation-closes).
- **A desktop that listens always still needs the wake word.**
- **On a personal device that is unlocked every voice is taken as its
  owner's** (decisions 2441 and 2587): after the wake word, in a follow-up
  and over an answer. This is one rule for a person's own computer, phone,
  tablet and [web app](../clients/web-voice.md#voice-and-chat). Nobody is
  refused or asked to say it again, and no recorded voice is needed. So
  whoever is at the unlocked device asks with its owner's permissions, as
  with the talk key. The device says whether it is locked, and what it was
  when the speech began counts.
- **A personal phone or tablet that is locked checks its owner's voice on
  the wake word and the request after it, together** (decision 2358). The
  rules below for a voice that is not recognised are for it. The wake word alone is about one second
  of speech, too little to know a voice by. A request that is clearly
  somebody else's gets no rights from the owner's wake word, see [the match
  on a person's own computer](speaker-identification.md#the-match-on-a-persons-own-computer). A follow-up after a "keep
  listening" tag may come from anyone, as on any device. Once the
  conversation ends, the wake word is needed again, and the owner's voice
  with it.
- **A voice that is not recognised is asked once to say it again**
  (decision 2357): "Can you say that again?". The device then listens for
  8 seconds, and the wake word may be left out. Whoever speaks is matched,
  on what they say then only, also when the recording of the owner's voice
  is deleted meanwhile. "Stop" ends it. This does not happen while a
  question of the assistant waits: that stays open as it is, see below.
- **A call gives no rights to what was said before it.** Words that are
  still being matched when the call starts are dropped. Words that were
  not matched yet are matched, and speak for their own voice only.
- **A second miss gets a short refusal** (decision 2261): "Sorry, I
  don't recognise your voice.", spoken and in the conversation on the
  screen. Nobody carries on as a guest there, also where guests are
  allowed. The strictness is that of the assistant that was called. A
  voice that cannot be matched, for example because the speaker model is
  missing, is refused at once.
- **A refused voice does not end a question that the assistant asked,** on
  any device. It can be answered for the time it had left when that voice
  began to speak. From then on every voice that answers it is matched and
  speaks for itself only (decision 2299): the stranger is still in the
  room. On a locked personal device only the owner is accepted.
- **A computer needs no recorded voice for the wake word** (decision
  2441). It does need one to [listen on after an
  answer](#how-a-conversation-closes), and the Listening page says so, with
  "Record your voice".
- **Three switches say when a personal phone or tablet hears the wake
  word:** with the app open, with the app closed, and locked (decision
  2351). Only the last one needs the owner's recorded voice (decisions 2352
  and 2587), and there the wake word works for the owner alone. The pages
  where a voice is recorded say so. Only the lock decides, so with the app
  closed on an unlocked device every voice counts too, and no recorded
  voice is needed (decision 2593).
- **Listening on after an answer stays off on a phone or tablet until the
  owner turns it on** (decision 2593). It still needs their recorded voice,
  so that a television ends it, as on a computer. A personal web app does
  the same.
- **It listens only while the computer is unlocked.** Keeping an account
  unlocked only skips the passcode at unlock. It does not make the
  desktop listen while the computer is locked.
- **It pauses while another application records from the microphone,**
  such as a call, however long that takes. The Listening page names the
  application. The push-to-talk key, the bound command and a call with
  Heem still work (decision 2263). How the client knows is in
  [desktop](../clients/desktop.md#other-applications-that-record).
- **When another application starts to record during a conversation,** Heem
  stops listening at once (decision 2264). What was said until then is
  still answered, an answer that is being given is spoken to its end, and
  the conversation closes after the long silence.

### Push-to-talk with the message

How a held key is handled, as the bullet above says.

- **The assistant that answers** is the one of the open conversation,
  otherwise the one the device's setting names: the last one picked on
  the device, which is the default, or one chosen assistant. One that is
  no longer on the device is passed over, and with none left to choose
  the first assistant assigned to the device answers. The message names
  no assistant (decisions 1980 and 2242).
- **A hold that ends without a release is dropped.** This happens when
  the computer locks or the keys are changed. The message has a third
  value, "cancelled", for it (decision 1981).
- **Pressing while the reply plays: it stops when you speak.** The reply
  plays on until the person really says something, and then it stops
  (decision 1982). This does not change decision 1100, which stays for
  speech without the key.
- **(reading)** While the key is held, the reply stops for good at the
  first recognised words, without the 2 seconds of speech of decision
  1100. With a recogniser that gives no text while someone speaks, that
  is the first short pause or the release.
- **(reading)** A tap, or a hold with no words, leaves the reply playing
  to its end.
- **(reading)** Words said from the press on belong to the request, also
  those said before the reply stopped. The reply's own sound does not
  count as words.
- **Pressing while the assistant is thinking** replaces the request that
  is being worked on. What tools already did stays done (decision 1983).
- **(reading)** The request being worked on is replaced only once words
  are said in the hold. A tap while thinking changes nothing.
- **There is no longest hold for now** (decision 1986).
- **A wake phrase said while the key is held** ("Hey Jeff, what time is
  it") does not wake or choose anybody on this device. The whole text
  goes to the assistant of decision 1980 (decision 1987).
- **(reading)** A press during a call started with a button is ignored,
  since a call listens without a wake word until it ends (see
  [how a conversation closes](#how-a-conversation-closes)). The call
  still answers at each pause.

## Open questions

- A reminder that an approval waits comes after 30 seconds of silence. A
  spoken conversation closes after the same 30 seconds, so there the
  reminder has no conversation left to come in, unless the household's
  silence is longer. Does it come earlier in a spoken conversation, or is
  the notification enough? See [approvals](../server/approvals.md).
- How long does a person's own computer listen on after an answer, without
  the talk key or the wake word? (from feedback 42 and 43) Reading: until
  the long silence, 30 seconds by default, and then its window goes away.
  Its owner can turn it off, and it needs their recorded voice.
- Push-to-talk, the reply while the key is held (decision 1982).
  Reading: while the key is held, the reply stops for good at the first
  recognised words, without the 2 seconds of speech of decision 1100,
  which stay for speech without the key. With a recogniser that gives no
  text while someone speaks, that is the first short pause or the
  release. A tap, or a hold with no words, leaves the reply playing to
  its end. Words said from the press on belong to the request, also those
  said before the reply stopped. The reply's own sound does not count as
  words.
- Push-to-talk, pressing while the assistant is thinking (decision 1983).
  Reading: the request being worked on is replaced only once words are
  said in the hold. A tap while thinking changes nothing.
- Talking while the assistant thinks. Reading: an answer that is ready
  waits until the person is done speaking, 30 seconds at most. What one
  recognised speaker said meanwhile is one next request. The newest 8
  turns are kept, for 2 minutes. "Stop" alone drops the request being
  worked on.
- Push-to-talk, pressing during a call started with a button.
  Reading: the press is ignored, since a call listens without a wake
  word until it ends. The call still answers at each pause.
