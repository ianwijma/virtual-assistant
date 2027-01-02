# Voice cloning

How a household makes a voice from recordings, at ElevenLabs or Cartesia,
and gives it to an assistant. Part of [the voice design](README.md). How a
cloud voice speaks is in [text to speech](text-to-speech.md#cloud-voices),
and how the pages look is in
[the admin panel](../../visual/admin-panel.md#figures-and-voices).

Status: agreed by the owner on 2 January 2027. Nothing here is built yet.
The names of the tables are reviewed in the pull request that builds them.

## How a voice is made

```text
 admin's browser                 server                       company
 ───────────────                 ──────                       ───────
 name, whose voice,
 permission
 record or upload
 which company
 Make the voice     ── WAV ───▶  keep the recordings
                                 send them            ─────▶  makes the voice
                                 keep the voice's id  ◀─────  (about 4 seconds)
 listen, give it to ◀──────────  it is in every voice list
 an assistant
```

1. **The admin gives a name and says whose voice it is,** and ticks "This is
   my voice, or I have this person's permission". Without the tick there is
   no voice.
2. **They record or upload.** Recording shows short sentences to read, one
   at a time. Uploading takes one or more sound files that the browser can
   play, with any words in them: nobody has to read a set text. The
   recordings stay in the page until "Make the voice": whoever leaves before
   that leaves nothing behind, and the page asks first.
3. **They choose the company:** each one with a key, or both. The page says
   that the recordings are sent there, and one line for each what it may do
   with them: ElevenLabs gets a lasting licence on the voice, and Cartesia
   may train on the recordings.
4. **The server keeps the recordings and makes the voice,** at each company
   apart. It can speak at once.
5. **They listen to it** and choose which assistants get it. With a voice at
   both companies they choose which of the two, per assistant.

Nothing changes in how an assistant speaks. A cloned voice is a cloud voice
with an id such as `elevenlabs:abc`, with the same fallback, the same line
about where the text goes, and the same settings.

## The two companies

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
first one in front.

**The better kind, later.** Both also offer a "professional" voice. It needs
at least 30 minutes of sound, hours of waiting and a dearer plan.
ElevenLabs also has the person read lines aloud as proof. This is not
built now.

## The recordings

- **60 to 90 seconds in all is the goal, 10 is the least.** That is about
  twelve sentences.
- **What counts is clear speech of one person,** in any words. Music, echo
  and other people talking make the voice worse. The tab for uploading says
  so in one line.
- **Of a large upload the first three minutes are used,** in the order of the
  list. ElevenLabs says that more hardly helps and can make the voice less
  steady. The page shows what is left out. That part is not sent and not
  kept.
- **The clearest file belongs on top,** and the files can be put in another
  order. `sonic-3` uses only the first 10 seconds, so the browser also cuts
  the silence at the start of a file.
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

## Who can use it

- **A cloned voice is for the whole household,** and shows in the voice list
  of every assistant, in a group "Cloned voices" above the company's own.
- **Only an admin makes or removes one.** It uses the household's key.
- **A member can choose a cloned voice for their own assistant.** Every other
  cloud voice is only an admin's to choose, as it spends the household's
  key. A member's page so gets the voice selector, with the cloned voices
  and the household's voice in it.
- **A member asks for a list of its own,** `speech.list_cloned_voices`: the
  name, the company and the id of each voice that is ready. Whose voice it
  is, and who uses it, is only for an admin. The list of all voices stays an
  admin's.
- **A member can play one** before choosing it, with a fixed sentence. The
  test with words of one's own stays an admin's.
- **The server checks the choice** in the same step that stores it: a
  member's cloud voice must be a ready one in `cloned_voice_copies`. Nobody,
  an admin neither, can choose a cloned voice that is not ready or is being
  removed. That holds for an assistant, for the household's voice, and for
  an undo from the audit log.

**Removing a voice** removes it at every company that has it. A copy at one
company can be removed alone: the recordings then stay, with the other. The
page names the assistants that use it and asks first.

1. In one step in the database: the copies become `removing`, the
   assistants that used them go back to the household's voice, and when it
   was the household's voice, the server's own voice takes its place, with
   its provider. So nothing points to a voice that is going. From then on no
   list of voices to choose from has it.
2. Then the server deletes it at the company. "Not found" there counts as
   deleted.
3. Then the rows go, with the recordings when it was the last copy.

When the company cannot be reached, the voice stays in the admin's list as
"Removing", and the server tries again every hour and at each start.

## Listing the voices

The list asks each company for the household's own voices first, in a request
of its own, and then for the rest. Without that a cloned voice at Cartesia
is not found: it did not come in the first hundred, and the server stops at
five hundred.

| | How own voices are asked for |
|---|---|
| ElevenLabs | `GET /v2/voices?voice_type=personal` |
| Cartesia | `GET /voices?is_owner=true` |

A voice that was made on the company's own website shows there too, without
recordings and without the name of a person. It counts as one of the
company's voices, so only an admin chooses it.

## When it fails

| What the company says | What the page says |
|---|---|
| The key may not make voices | "This key may not make voices. Allow it at ElevenLabs, or use another key." |
| The plan has no cloning | "Your plan at Cartesia has no voice cloning." |
| No place left | "All 10 voices of your plan are in use. Remove one first." |
| The recording is not good enough | "The recording is too short", or what it names |
| It wants proof first | "ElevenLabs wants to check this voice first. Do that on its website." The voice is kept and cannot be chosen yet |
| No answer in 60 seconds | "No answer from ElevenLabs yet. Heem keeps looking." After 10 minutes: "No answer from ElevenLabs. Your recordings are kept." with Try again |

ElevenLabs asks for proof when the recording sounds like a protected voice,
such as that of a known person.

- **Each company succeeds or fails by itself.** When one made the voice and
  the other refused, the voice is there and can be used. The page shows
  which one failed and why, with "Try again" for that one only.
- **A voice that no company made** stays on the Talking page as "Not made",
  with Try again and Remove. Its recordings are kept until then.
- **A request without an answer may have worked.** So that no voice is made
  twice or left behind, the server stores the copy as `making` before it
  asks, and puts its own key of the voice in the description it sends.
  - Without an answer the copy stays `making`. The server looks for its key
    among the own voices of the company every minute, and at its start.
    When it is there, that is the voice. After 10 minutes the copy is
    `failed`, and can be tried again.
  - So a second request can go out while the first still comes through. The
    company offers no way to rule that out, and waiting for ever would block
    the voice. Therefore the server looks for doubles every time it lists
    the own voices: of two with the same key it keeps the one it knows and
    deletes the other at the company.
  - A copy that is removed while it is not known whether it was made stays
    `removing` until the company, asked a day later or more, has no voice
    with its key. While the company cannot be reached, the row stays.
  - The server never touches a voice whose key it does not know: another
    Heem may use the same account.

## How it is kept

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

**`cloned_voice_copies`:** one row for each company that was asked.

| Column | What it holds |
|---|---|
| `cloned_voice_id`, `provider_name` | The key together |
| `provider_voice_id` | The company's own id, which an assistant holds as `elevenlabs:<id>`. Empty until the company made it. Unique together with `provider_name` |
| `copy_state` | `making`, `ready`, `needs_proof`, `failed` or `removing` |
| `failure_text` | Why it failed, for the admin. Empty when it did not |

**`cloned_voice_recordings`:** one row for each recording. The sound is in
the table, as for every
[voice recording](speaker-identification.md).

| Column | What it holds |
|---|---|
| `cloned_voice_id`, `recording_position` | The key together |
| `recording_wav` | The sound, as a blob: about 5 MB a minute |
| `duration_ms` | Its length |
| `sentence_text` | The sentence that was read. Empty for an upload |

`assistants.voice_id` stays as it is.

**In the code:** a second interface beside the one that speaks, in
`crates/voice/src/cloud`, with three calls: make, list own, remove. Each
company is one file behind it, so another company, or a model at home, can
be added later. The keys stay in the vault under the names they have.

## The pages Talking and Listening

They take the place of the page "Speech". No setting changes its name or
its place in the database.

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
- That ElevenLabs gives the description of an own voice back in its list.
  Cartesia did in the test. If ElevenLabs does not, the key goes in the name
  until the voice is found, and the voice is then renamed.

Not looked at: how much a cloned voice sounds like the person. That takes a
real recording and the owner's ear.

## Later

- Professional voices.
- Cloning on the home server. Nothing was checked for this yet. It would
  keep the recordings and the words at home.
- A newer model of Cartesia, which uses 60 seconds of a recording in place
  of 10.

## Open questions

None at the moment. Two readings are under "To confirm" in
[the open questions](../../../open-questions.md#your-own-assistant-figures-and-voices).
