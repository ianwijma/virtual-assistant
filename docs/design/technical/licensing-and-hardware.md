# Licensing and hardware

The licence of the project and what the hardware goal requires of the
design. Part of [the technical design](README.md).

Status: draft.

## Licence

- The project is open source under GPLv3. Our own code is under "GPLv3
  or later": every crate and package carries `GPL-3.0-or-later`.
- It earns money later by selling hardware, not software.
- Every dependency, model and voice must allow use in hardware that is
  sold.
- No tool checks the licences of dependencies. A dependency with a new
  licence is checked by hand. For TypeScript
  packages these are allowed beside the usual ones: 0BSD, BSD-2-Clause
  and Blue Oak 1.0.0 in general; OFL-1.1 only for the two font
  packages; and CC BY 4.0 only for `caniuse-lite`, a build tool's data
  that is not shipped.
- Buyers of hardware must be able to install modified software on it. This
  fits "own your own assistant".
- Apple's App Store terms conflict with the GPL. So the licence gets an
  additional permission under section 7 of the GPLv3 that allows
  distribution through app stores. It is added before the first outside
  contribution, so that all code carries it. The iOS build uses no
  dependency under the GPL that lacks such a permission.

## Hardware goal

Selling hardware is well beyond the first release, but it constrains the
design now:

- The server is one self-contained binary that runs on low-power ARM
  boxes, with no cloud dependency and simple updates.
- Pairing and first-run setup must work for a non-technical person.
- A local AI model (through Ollama) is the likely brain of a box, so the
  system must be fully usable without any cloud provider.

## Bundled assets

The fonts, icons, sounds and logo shipped in every client must allow use
in hardware that is sold. The list, and what is checked of each licence,
is in [design tokens](design-tokens.md).

- Inter and JetBrains Mono are under the SIL Open Font License 1.1 with
  no Reserved Font Name, and the Phosphor icons are under the MIT
  licence. They are bundled as they are, and every app has a "Licences"
  screen under About, generated at build time, with each copyright line and
  licence text.
- Our own icons and sounds are under CC BY-SA 4.0.
- The name "Heem" and the logo are not under a free licence. They are the
  owner's trademark, with a notice under GPLv3 section 7(e) in the
  licence file and a short trademarks file. A fork may say "based on
  Heem", but must rename itself and replace the logo. Registering the
  mark is a later step.
- Live2D and Spine are ruled out for the characters' figures: Live2D
  needs a signed release licence, and Spine needs every user of the
  product to hold an editor licence. See
  [assistant visuals](../visual/assistant-visuals.md).
- The figures are drawn with three.js and `@pixiv/three-vrm`, both under
  the MIT licence. The project's own figures are under CC BY-SA 4.0. See
  [the figure framework](figure/README.md).
- The product name is "Heem".

## Speech models and voices

The defaults and the suggestions are chosen to allow hardware that is
sold. See [speech to text](voice/speech-to-text.md) and
[text to speech](voice/text-to-speech.md).

| Model or voice | Licence | Use |
|---|---|---|
| Moonshine | MIT | Default speech to text |
| Moonshine, the older models for languages other than English | Non-commercial | Not used |
| Parakeet-TDT 0.6B v3 | CC-BY-4.0, needs attribution | Suggested for bigger machines |
| Whisper | MIT | Allowed; it does not stream |
| Piper voice "ljspeech" | Public domain: [its publisher](https://brycebeattie.com/files/tts/) releases the LJSpeech medium and high model files as public domain | Default voice |
| Kokoro-82M | Apache-2.0 | Suggested voice |
| Kyutai Pocket TTS | CC-BY-4.0; each voice has its own licence | Suggested voice |
| Piper voice "lessac" | Trained on restricted data | Not used |
| 3D-Speaker CAM++, Chinese and English | Apache-2.0; its training data is not named | The speaker model |
| WeSpeaker ResNet34 and CAM++, trained on VoxCeleb | [Follow the licence of their data](https://github.com/wenet-e2e/wespeaker/blob/master/docs/pretrained.md): VoxCeleb, CC BY 4.0 and offered for research purposes | Not used, by the rule below |
| sherpa-onnx 2 | Apache-2.0 | The library that runs the speech to text, speech finding, speaker match and wake word models |
| `ort` and ONNX Runtime | MIT or Apache-2.0; MIT | Run the Piper and Kokoro voice files; one copy of ONNX Runtime, the one sherpa-onnx brings |
| espeak-ng | GPL-3.0-or-later, with its data | Makes the phonemes for Piper and Kokoro. Built from source in our build; its sources must ship |

- **The espeak-ng sources ship with each release.** The release holds the
  espeak-ng 1.52.0 source archive and the built `espeak-ng-data` next to
  the server, as GPLv3 asks. See
  [text to speech](voice/text-to-speech.md#local-voices). The admin
  panel's build is in the archive too, as `admin/` next to the server. See
  [web admin](clients/web-admin.md#how-it-is-built).
- **The default model and voice are downloaded, not bundled.** The
  server downloads them when it is first set up, with their attribution
  shown. This keeps the package small and lets the set-up suggest or
  download other models. A package with everything inside may come
  later; it is not part of the first release.
- **Only Kyutai Pocket TTS voices that allow commercial use are offered.**
  Its voice catalogue mixes voices whose own licence allows commercial use,
  such as CC BY 4.0 and CC0 ones, with ones that do not. The others are not
  shown.
- **The licence of the weights decides, not the training data.** A model
  may be used when its publisher licenses the weights for commercial use
  and attaches no non-commercial term to them, also when the data it was
  trained on is for research only or is not named. The data is noted in
  the table. A model whose publisher ties the weights to the licence of
  the data is not used. See
  [speaker identification](voice/speaker-identification.md#the-model).
  Two earlier choices stand as they are: the Piper voice "lessac" is not
  used, and the project trains its own model for the later
  [wake word](voice/wake-word.md) detector. The wake word research,
  after the first release, checks the published model's weights against
  this rule.

## Referral links

Where the system suggests a paid service, such as a cloud speech provider
or an AI provider, it uses a referral link when that service has a
referral programme. The small return helps keep the project running.
This applies throughout the project, not only in set-up. A referral
link is marked as a referral link, next to the link. Only ElevenLabs has
a programme that the project can use today (verified from documentation
on 30 November 2026). The package Cloud speech shows the ElevenLabs
referral link with its mark where the Speech page and the set-up suggest
ElevenLabs, in two small pull requests: one in the admin panel's Speech
page and one in the speech pane of the first-run set-up (decision 1619).

On the Speech page, a line "Get an ElevenLabs key" with the link shows
under the household voice choice when an ElevenLabs voice is chosen. In
the speech pane of the set-up, the line "You can add a cloud voice later,
such as ElevenLabs" under the lead text carries the link. In both, the
words "Referral link" stand after the link, in the small muted text style.
A badge is not used. Until the project has its referral address, the link
goes to the ElevenLabs website without the mark; the mark shows once the
address is a referral address.

The real server lists only the installed local voices, so no ElevenLabs
voice can be chosen on the Speech page there yet. For now the Speech page
link is shown on the admin panel's own preview of the page, and the
set-up pane against the real server. Bringing the cloud voices into the
server's list of voices is not part of Cloud speech. The Speech page link
shows on the real server from then on.

## Verified and assumed

Verified:

- The publisher of the LJSpeech Piper models marks the medium and high
  model files as public domain, and the Kyutai voice catalogue holds
  voices under non-commercial licences too, as checked on 30 November
  2026.
- Live2D and Spine do not fit GPLv3 and hardware that is sold, as checked
  on 28 November 2026 from each project's own pages.
- `@pixiv/three-vrm` 3.6 is under the MIT licence, as checked from
  documentation on 29 November 2026 in
  [a JavaScript front end](../../reference/javascript-front-end.md).

Known traps, from the earlier voice assistant:

- Its default local voices are for non-commercial use only.
- Some speech recognition models have no clear licence.
- The free weather service it uses is for non-commercial use.

Third-party service terms that bind the product:

- YouTube's developer policies allow selling a device that runs a client of
  its API, on conditions: the video stays visible, no audio-only or
  background play, and no API key in open-source code. See
  [media sources](media-sources.md).
- Spotify's developer policy bans an assistant that controls Spotify by
  voice, and no Spotify client may be shipped by Heem. So Spotify is not
  in the first release. See [media sources](media-sources.md#spotify).

Assumed:

- three.js is under the MIT licence. It is checked when it is added.

## Models and notices

The models the server runs on a fresh machine are downloaded at set-up,
not shipped in the release.

- The catalogue of models is a data file, `crates/voice/models.toml`. The
  server and the licence generator both read it. Each entry holds the
  key, the kind, the files, the upstream address, the SHA-256, the size,
  the licence and the attribution line.
- The files come from upstream (the k2-fsa GitHub releases and Hugging
  Face `rhasspy/piper-voices`). Each file is checked against its pinned
  SHA-256. The server patches Piper files on load (decision 918), so the
  checksum is of the downloaded file.
- Set-up downloads four models: Moonshine tiny int8, Silero VAD, the
  Piper voice ljspeech (medium) and 3D-Speaker CAM++. Kokoro is not
  downloaded.
- The speech step of the set-up shows them with their licence and
  attribution; see [admin panel](clients/web-admin.md#first-run-setup).
- Each app has an About entry: in the admin panel a side-bar entry, in
  the client Settings -> About. It opens the Licences screen.
- The Licences screen is one list grouped by kind (Models and voices,
  Fonts, Icons and sounds, Libraries). A row opens the copyright lines
  and the full licence text.
- The list is one list for the whole workspace, the same in every app.
  It has everything: every Rust crate of the whole repository including
  `xtask`, with build, test-only and development dependencies, the crates
  of the Tauri `src-tauri` folders, and every TypeScript package,
  development dependencies included.
  The client also lists the server's models. It is made at build time by
  `xtask licences` and ignored by git. Type checks and Storybook use a
  small fixture.
- A CI job downloads the catalogue files, checks the pinned checksums and
  runs the model tests. It also runs weekly, so that a moved upstream
  file is seen early.
- The release ships a plain-text `THIRD-PARTY.txt` next to the server,
  made from the same generator output.
- The AppImage of the desktop app carries system libraries, such as
  WebKitGTK, that the generator does not list. A notices file inside the
  AppImage names them. It is made during the build from the packages
  used, with links to their sources.
- The container image of the server carries such a notices file too, for
  the system packages of Debian in it.
- The AppImage carries FFmpeg, so that video and AAC sound play. Some of
  its codecs are covered by patents. The `.deb` does not carry it: it uses
  the system's own.

## Open questions

- Which address is the ElevenLabs referral link, and where is it kept?
  No document gives the address.
  Feedback (19 December 2026): the owner has no referral address yet.
  The two pull requests (#565, #566) link to the plain ElevenLabs
  website until the owner gives the address.
- In the package Cloud speech: what does the ElevenLabs link show until
  the owner has a referral address? Feedback (19 December 2026): "No,
  leave it for now. Just have it linked to the websites for now until we
  update the actual referral links."
  Reading: until the owner gives a referral address, the link goes to the
  plain ElevenLabs website without the mark; the mark shows as soon as
  the address is a referral address. With the plain address the two pull
  requests may be merged.