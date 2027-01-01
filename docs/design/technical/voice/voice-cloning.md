# Voice cloning

How a household makes a voice from recordings, at ElevenLabs or Cartesia,
and gives it to an assistant. Part of [the voice design](README.md). How a
cloud voice speaks is in [text to speech](text-to-speech.md#cloud-voices).

Status: a proposal, written for the owner to review. The owner decided on 2
January 2027 that voices can be cloned in the admin panel at both companies,
and that a cloned voice is shared with the household by default. The rest is
proposed.

## Proposal: how a voice is made

```text
 admin's browser                 server                       company
 ───────────────                 ──────                       ───────
 name, whose voice,
 permission
 record or upload   ── WAV ───▶  keep the recordings
 Make the voice     ──────────▶  send them            ─────▶  makes the voice
                                 keep the voice's id  ◀─────  (about 4 seconds)
 listen, give it to ◀──────────  it is in every voice list
 an assistant
```

1. **The admin gives a name and says whose voice it is,** and ticks "This is
   my voice, or I have this person's permission". Without the tick there is
   no voice.
2. **They record or upload.** Recording shows short sentences to read, one
   at a time. Uploading takes any sound file the browser can play.
3. **They choose the company:** each one with a key, or both. The page says
   that the recordings are sent there.
4. **The server makes the voice** and it can speak at once.
5. **They listen to it** and choose which assistants get it.

Nothing changes in how an assistant speaks. A cloned voice is a cloud voice
with an id such as `elevenlabs:abc`, with the same fallback, the same line
about where the text goes, and the same settings.

## Proposal: the two companies

Both offer a voice from a short recording ("instant"), with one request.

| | ElevenLabs | Cartesia |
|---|---|---|
| Request | `POST /v1/voices/add` | `POST /voices/clone` |
| Recordings | Several files | One file, at most 16 MB |
| Best length | 1 to 2 minutes | 10 seconds for `sonic-3`, which uses no more. Up to 60 for newer models |
| Removes noise | Yes, a switch | No |
| Plan | Starter and up, with 10 voices | Pro and up |
| Ready | At once | At once |
| Speaks with our model | Yes, `eleven_v4_turbo` and `eleven_flash_v2_5` | Yes, `sonic-3` |
| Gives the times of the words | Yes | Yes |
| Asks for permission in the request | No, so we ask | No, so we ask |

**One set of recordings serves both.** The server sends ElevenLabs all of
them. For Cartesia it joins them into one file of at most 60 seconds, the
first sentence in front.

**The better kind, later.** Both also offer a "professional" voice. It needs
at least 30 minutes of sound, hours of waiting and a dearer plan.
ElevenLabs also has the person read lines aloud as proof. This is not
built now.

## Proposal: the recordings

- **60 to 90 seconds in all is the goal, 10 is the least.** That is about
  twelve sentences.
- **The browser makes one form of every recording:** mono WAV, 16 bits, at
  44.1 or 48 kHz. It already turns its own recordings into plain sound for
  the microphone test. The server so never reads a sound format of others.
- **The browser's echo and noise filters are off** while recording for a
  voice, since they change how it sounds.
- **A recording that is too quiet, or has clipped, is named** before
  anything is sent, as when a person
  [records their own voice](../../visual/voice-enrolment.md#recording).
- **The recordings stay on the home server,** so the voice can be made again
  at the other company or with a better model. Neither company gives a voice
  back. They are deleted with the voice, and an admin can delete only the
  recordings.
- **They have nothing to do with voice recognition.** What a person records
  so that Heem knows them is never used to make a voice, and is never sent
  to a company.

## Proposal: who can use it

- **A cloned voice is for the whole household,** and shows in the voice list
  of every assistant, in a group "Cloned voices" above the company's own.
- **Only an admin makes or removes one.** It uses the household's key.
- **A member can choose a cloned voice for their own assistant.** Today only
  an admin chooses a cloud voice, as it spends the household's key (decision
  2215). That stays so for every other cloud voice.

**Removing a voice** deletes it at the company, then the recordings and the
row. The page names the assistants that use it and asks first. They go back
to the household's voice. When the household's voice itself is removed, the
server's own voice takes its place. When the company cannot be reached, the
voice stays in the list as "Removing" and the server tries again.

## Proposal: listing the voices

The list asks each company for the household's own voices first, in a request
of its own, and then for the rest. Without that a cloned voice at Cartesia
is not found: it did not come in the first hundred, and the server stops at
five hundred.

| | How own voices are asked for |
|---|---|
| ElevenLabs | `GET /v2/voices?voice_type=personal` |
| Cartesia | `GET /voices?is_owner=true` |

A voice that was made on the company's own website shows there too, without
recordings and without the name of a person.

## Proposal: when it fails

| What the company says | What the page says |
|---|---|
| The key may not make voices | "This key may not make voices. Allow it at ElevenLabs, or use another key." |
| The plan has no cloning | "Your plan at Cartesia has no voice cloning." |
| No place left | "All 10 voices of your plan are in use. Remove one first." |
| The recording is not good enough | "The recording is too short", or what it names |
| It wants proof first | "ElevenLabs wants to check this voice first. Do that on its website." The voice is kept and cannot be chosen yet |
| No answer in 60 seconds | "No answer from ElevenLabs. Your recordings are kept. Try again." |

ElevenLabs asks for proof when the recording sounds like a protected voice,
such as that of a known person.

## Proposal: how it is kept

Three tables, since one voice can be at two companies and has several
recordings:

**`cloned_voices`:** one row for each voice a household made.

| Column | What it holds |
|---|---|
| `cloned_voice_id` | The key, made by the server |
| `voice_name` | The name people see |
| `speaker_name` | Whose voice it is, as the admin wrote it |
| `permission_confirmed_by_person_id`, `permission_confirmed_at` | Who ticked the line, and when |
| `created_at` | When it was made |

**`cloned_voice_copies`:** one row for each company that has it.

| Column | What it holds |
|---|---|
| `cloned_voice_id`, `provider_name` | The key together |
| `provider_voice_id` | The company's own id, which an assistant holds as `elevenlabs:<id>` |
| `copy_state` | `ready`, `needs_proof` or `removing` |

**`cloned_voice_recordings`:** one row for each recording.

| Column | What it holds |
|---|---|
| `cloned_voice_id`, `recording_position` | The key together |
| `recording_file_name` | The file in the folder `voice-recordings` |
| `duration_ms` | Its length |
| `sentence_text` | The sentence that was read. Empty for an upload |

`assistants.voice_id` stays as it is.

**In the code:** a second interface beside the one that speaks, in
`crates/voice/src/cloud`, with three calls: make, list own, remove. Each
company is one file behind it, so another company, or a model at home, can
be added later. The keys stay in the vault under the names they have.

## Proposal: Speech becomes Listening and Talking

The page "Speech" is split in two. No setting changes its name or its
place in the database.

| Page | What it holds |
|---|---|
| Talking | The household's voice, its language and a test; the cloned voices; the companies that speak, with their keys |
| Listening | Speech to text with its company, key and test; how long Heem waits when you pause; the wake word; the advanced numbers and the sound clips |

- **ElevenLabs does both with one key.** Both pages show it as set up, and
  the key can be given on either. It is the same key in the vault.
- **Each page has its own save bar,** and its own unsaved changes.
- **The address `/speech` goes away.** Nothing is kept for old links.

## Verified and assumed

Tested on 2 January 2027 with the keys of the development machine, once at
each company, with 13 seconds of a made-up computer voice. Both voices were
deleted after the test.

| | ElevenLabs, Starter | Cartesia |
|---|---|---|
| Making the voice | 3.6 s | 3.5 s, with the API version we use now |
| In the list we ask for now | Yes | Not in the first hundred |
| In the list of own voices | Yes | Yes |
| First sound of the first sentence | 4.3 s with v4 Turbo, 1.8 s with Flash | Not measured |
| Times of the words | Every character | Every word |
| Deleting | Works | Works |

Read in the companies' documents on 2 January 2027: the plans, the lengths,
the formats and the terms.

To know before choosing a company:

- **ElevenLabs takes a lasting licence** on the voice that is uploaded. Its
  use for training can be switched off in the account, for what comes after.
- **Cartesia may train on uploads,** with a form to refuse. Its privacy text
  says that the service is meant for people in the United States.

Assumed:

- That the slow first sentence of a new voice at ElevenLabs is only the
  first. It was measured once. If not, the server says one sentence after
  making the voice, so that nobody waits for it.
- What each company answers when no place is left. It was not tried.

Not looked at: how much a cloned voice sounds like the person. That takes a
real recording and the owner's ear.

## Later

- Professional voices.
- Cloning on the home server. Nothing was checked for this yet. It would
  keep the recordings and the words at home.
- A newer model of Cartesia, which uses 60 seconds of a recording in place
  of 10.

## Open questions

They are in [the open questions](../../../open-questions.md#your-own-assistant-figures-and-voices),
with suggested answers:

- Agree to the proposal for cloning voices.
- May a member choose a cloned voice for their own assistant?
- Do the recordings stay on the home server?
