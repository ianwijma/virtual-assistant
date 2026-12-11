# Assistants

The assistant as a character. Part of [the voice design](README.md).

Status: draft.

## Design

An assistant is an entity on the server, and it is the same on every
device. A household can have several, each a distinct character.

| Part | What it holds |
|---|---|
| Identity | Name, wake words, voice, [character](character.md) and personality |
| Brain | The [AI provider](../server/ai-providers.md) that answers |
| Abilities | The [modules](../modules/README.md) it has. A module is a set of tools, and the same module can be given to several assistants |
| Scope | The whole household, or one person |

- **There is a default household assistant.** First-run setup creates
  it, with the butterfly as its figure and the name "Heem", which an admin
  can change later. It starts with one wake phrase, "Hey" plus its name
  (for example "Hey Jeff"), following the name chosen in set-up. It is made when the AI provider pane of the set-up is
  saved, with the `setup.ai_provider` message; the model is left empty
  until the AI providers thread settles each provider's default. It is used by everyone and on every device, personal devices
  included, until someone customises it or makes their own. It is a
  starting point, with every module switched on. It can be
  removed, provided other assistants cover what it did, such as answering
  guests. The last remaining assistant cannot be removed.
- **Assistants are assigned to devices:** to chosen devices, or to all of
  them. A device answers only for the assistants assigned to it.
- **Only an admin assigns an assistant to a household device.** A person
  puts their own assistant on their own devices.
- **An assistant does not follow its person.** A personal assistant is on
  a household device only if it is assigned there. Nobody is tracked
  through the home.
- **People can create their own assistants,** and configure them as they
  like.
- **A person's own assistant answers only that person,** unless they
  share it with the whole household. Then everyone in the household may
  talk to it, each with their own permissions. Someone else who types to
  an assistant that is not shared is told "Sorry, this assistant is not
  shared with you."
- **An own assistant is never a guest assistant,** whoever owns it, an
  admin too. An admin's own assistant is a personal assistant like
  anyone's: it answers only the admin unless they share it with the
  household. Only a household assistant can be a guest assistant. A guest
  who types to an own assistant is told "Sorry, I only help people who
  live here."
- **An assistant's personality and purpose are a text of its record,**
  and part of the model's instructions. A kitchen assistant that talks
  like a well-known chef has that in its text. See
  [harness core](../harness/core.md).
- **Its wake phrases, voice and character are stored with the
  assistant** in the database: a table of wake phrases and fields on the
  assistant's record. They are not household settings. The tables are
  `assistant_wake_phrases` (`assistant_id`, `phrase_number`,
  `phrase_text`), `assistant_wake_phrase_spellings` (`spelling_number`,
  `spelling_text`) and `assistant_figure_choices` (`option_name`,
  `choice_name`); `voice_id` and `figure_id` are columns of
  `assistants`.
- **An assistant can act on another device,** such as "show it on my
  desktop" or "send this to my partner's phone". It may act on the
  speaker's own devices, on household devices and on other people's
  devices. The other person does not have to accept for now; that can be
  added later.
- **A conversation is remembered for a short time only.** Closing a
  conversation does not end its memory. The assistant remembers the
  conversation for the person who started it, for two minutes by
  default, on any device of the household where their voice is
  recognised. A household device closes the conversation sooner, as set
  out in [summoning](summoning.md), and the next wake word still carries
  on from the memory.
- **That memory is kept in memory, forgotten on restart.** After a
  restart of the server the next request starts fresh. The conversation's
  entries are stored anyway.
- **The text of a conversation is kept and listed in the chat,** apart
  from what the assistant remembers. A conversation is not deleted by
  default, and a person can always continue an old one: it starts again
  from its kept text, and the short memory above works as before (two
  minutes at first, at most an hour). An option, off by default, archives
  a conversation that has not been touched for a month, or for a time
  that can be set, and deletes it later. Only an admin switches it on,
  and it holds for the whole household. A new conversation starts with
  the "New conversation" button, or by itself when the person speaks or
  types after the earlier one is no longer remembered. See
  [the talking screens](../../visual/talking-screens.md).
- **The memory belongs to a person.** Another person who speaks next does
  not get it: the assistant does not know what they mean. For example,
  one person adds something to a secret Christmas shopping list. Another
  person who then asks for "the secret list from your memory" is told
  that the assistant does not know what they mean. The first person,
  coming back, gets it.
- **Guests share one memory.** A guest is treated as one user, since
  one guest cannot be told apart from another: all guests share one
  memory for the whole household. A recognised person does not get it,
  and a guest does not get a person's. It uses the household's value
  for how long a conversation is remembered: guests have no memory time
  of their own.
- **The time can be set, up to one hour at most for now.** It is set for
  each person, with a value for the whole household as the fallback.
  The order is the person's value, then the household's, then the
  2-minute default. There is no value for a device. A guest, or a speaker
  who is not recognised, gets the household's value, and the server's own
  check that a conversation has stopped uses the value of the
  conversation's person. The range is 1 second to 1 hour, and a changed
  value takes effect at once. See
  [settings](../server/settings.md#how-long-a-conversation-is-remembered).
  With a few minutes no compacting is needed.
- **Long-term memory comes after the first release.** An assistant keeps
  a fact when a person asks it to remember, or when it proposes one and
  the person agrees. A person sees, changes and removes their memories
  in the app. Nothing is forgotten by itself.
- **A long conversation is summarised for the model** when it no longer
  fits, and the full text stays in the history. This also comes after
  the first release.
- **A person can ask for the same data in two forms:** said out loud, or
  shown on the display.
- **A household display shows a person's own data when that person
  asks,** also when others are in the room. Asked for their list, the
  assistant says something like "Here's your list" and shows it. It may
  then ask whether to read the items out loud. On Yes it reads at most
  the first ten, then says there are more and asks whether to continue.
- **Remembering on request is a tool, not conversation memory.** "Remember
  this for me" is handled by the lists module. See
  [lists](../server/lists.md).
- An assistant always acts with the permissions of the person it is
  talking to. See [summoning](summoning.md).
- **A guest assistant answers anyone.** "Guest" is a setting of an
  ordinary assistant, and the default household assistant starts with it
  on. A guest assistant works at guest level for an unrecognised voice,
  and with the person's own permissions when it recognises them. Any
  other assistant refuses an unrecognised voice. There can be several
  guest assistants. Only a household assistant can be one, never a
  person's own assistant. See
  [identity and sharing](../server/identity-and-sharing.md).
- **Each assistant has a language.** It selects the speech-to-text model,
  the voice and the wake words that fit. Only English exists in the first
  release, but the setting is there from the start.
- **Each assistant has one AI provider,** chosen from those configured on
  the server. See [AI providers](../server/ai-providers.md).
- An assistant acting for a person can read what others have shared with
  that person.
- On a device with a screen, an assistant can answer with a screen. On a
  device without one, it answers by voice. See [A2UI](../a2ui.md).
- **Every assistant has a character,** with a configuration of its own:
  a figure, or a sound wave where it has none, and the figure's kind,
  colour or pattern. A character has no colours to set. See
  [character](character.md). How it looks is in
  [the visual design](../../visual/assistant-visuals.md).
- **A tablet with several assistants shows one figure at a time** on its
  idle screen. The server sends the device the list of the assistants
  assigned to it. See [household tablet](../clients/household-tablet.md).

## Talking to an assistant is a call

Talking to an assistant, by voice or by typing, is a call: one
conversation with a start and an end, which the server tracks.

- **A call has three controls:** Mute, Chat and End. A household device
  shows the same controls as a personal one.
- **Mute** mutes the microphone for the assistant, and the character
  looks muted. The device mutes and tells the server, which holds mute as
  a state of the conversation. Silence while muted does not close a
  conversation, and every screen of the call shows that it is muted.
- **End** ends the conversation.
- **Chat** changes the view only. The figure folds into a header above the
  conversation as live text, with a field to type in. The call goes on:
  changing the view never ends or restarts the conversation, so the
  server does not need to know which view is shown. Typing in that field
  is typing to the same conversation. See
  [summoning](summoning.md).
- **A line of text can show what is said.** It shows only what the
  assistant says, never the person's words. The server therefore sends
  the text the assistant speaks apart from the transcript of the person.
  The device remembers whether the line is switched on.
- **A call has no close timer.** It never closes on silence and ends only
  when the person ends it with End. A conversation started by the wake
  word on a household device closes after a time without speech. See
  [summoning](summoning.md).
- **The device sends three messages for a call:** `call.start`, which
  names the assistant, `call.mute`, with `muted` true or false, and
  `call.end`. The server answers with `voice.state`, `voice.text` and
  `voice.closed`. See [the protocol](../server/protocol.md).
- **A started call listens at once** for a request, as a desktop
  shortcut does. No wake word is needed to begin.
- **Mute leaves a turn in progress running.** Only sound after Mute is
  dropped.
- **The speaker of a call** is the device's person on a personal device.
  On a household device the speaker is not known at the start, and the
  request is identified as after a wake word. This is how typed text
  already finds its person.

## What is taken from the earlier voice assistant

The character idea is kept: an assistant with a personality, a voice and a
look. Its rules for when an assistant answers are not kept. They are
designed fresh in [summoning](summoning.md).

## Settings of an assistant

These values are starting points. Each, except where a row says
otherwise, can be changed per assistant, in a settings screen, and the defaults themselves can be revised as the system
is used.

| Setting | Default |
|---|---|
| How long a device listens after a "keep listening" tag | 8 seconds |
| How long a device listens for the request after a lone wake word | 8 seconds |
| How long a conversation is remembered | 2 minutes, and up to one hour at most for now. Set per person, with the household's value as the fallback |
| The silence that closes a conversation on a household device | 30 seconds at first. Set once for the server, and a device can differ |
| The silence that suggests the person has finished, so an answer can be prepared early | 250 ms |
| The silence that ends the person's turn | 600 ms |
| How strict voice recognition is | Strict: when in doubt, the voice is unrecognised |
| Recordings of each wake word when a person enrols | 5; a new wake word asks for new recordings |
| Sentences a person reads when they enrol | About 5, some 20 seconds in all |

- **Where the listening time after a lone wake word is kept.** The
  settings table holds only household, person and device values, so this
  setting has a table of its own, `assistant_listening_windows`, in a
  migration folder of Voice wired in the server: one row per assistant,
  `assistant_id` (the key, refers to `assistants`) and
  `listen_after_wake_ms`. An assistant with no row listens 8 seconds.
  The window after "keep listening" can be added later as a column.
  The assistant admin message carries it as a field of its own, and the
  admin handler writes it to that table. The time is allowed from 1 to 60
  seconds; the admin handler refuses a value outside that range.

## Open questions

- Reading: an admin's own assistant is a personal assistant like any other.
  It answers only the admin unless they share it with the household, and
  it is never a guest assistant. Only a household assistant can be a guest
  assistant.
- Where does an archived conversation show, and how long after it is
  archived is it deleted? See [the talking
  screens](../../visual/talking-screens.md).
- Reading: a call started on a personal device has that device's person
  as its speaker; on a household device the speaker is not known at the
  start, and the request is identified as after a wake word. This is how
  typed text already finds its person.
- During a call, is the wake word ever needed again, after an answer or
  after a listen that heard nothing? Suggested answer: no, the device
  listens without it for the whole call, until the call ends.
- The design says talking to an assistant, by voice or by typing, is a
  call, and the owner decided a call has no close timer. Is a
  conversation started by the wake word (or by typing) also a call
  without a close timer, or does only a conversation started with
  `call.start` have no close timer? Suggested answer: only a
  conversation started with `call.start` is a call without a close
  timer; a conversation started by the wake word or by typing still
  closes 30 seconds after the last speech, and silence while muted still
  does not close it.
- The open questions on long-term memory and on a long conversation are
  in [harness memory](../harness/memory.md#open-questions).
