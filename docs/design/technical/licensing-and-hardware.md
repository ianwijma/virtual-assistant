# Licensing and hardware

The licence of the project and what the hardware goal requires of the
design. Part of [the technical design](README.md).

Status: draft.

## Licence

- The project is open source under GPLv3.
- It earns money later by selling hardware, not software.
- Every dependency, model and voice must allow use in hardware that is
  sold.
- Slint is used under its GPLv3 option, at no cost on any platform,
  including hardware.
- Buyers of hardware must be able to install modified software on it. This
  fits "own your own assistant".
- Apple's App Store terms conflict with the GPL. Publishing there needs a
  contributor agreement for outside contributions.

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

- Inter and JetBrains Mono are under the SIL Open Font License, and the
  Phosphor icons are under the MIT licence, which the visual design
  states.
- Our own icons, logo and sounds are ours, and the licence we give them
  is not chosen.
- Live2D and Spine are ruled out for the characters' figures: Live2D
  needs a signed release licence, and Spine needs every user of the
  product to hold an editor licence. See
  [assistant visuals](../visual/assistant-visuals.md).
- The product name is a candidate. A trade mark search of the EU,
  Benelux, UK and US registers waits until the name is used in public.

## Referral links

Where the system suggests a paid service, such as a cloud speech provider
or an AI provider, it uses a referral link when that service has a
referral programme. The small return helps keep the project running.
This applies throughout the project, not only in set-up. A referral
link is not marked as one.

## Verified and assumed

Verified:

- Slint offers three licences: GPLv3, royalty-free with attribution (not
  for embedded devices), and commercial.
- Live2D and Spine do not fit GPLv3 and hardware that is sold, as checked
  on 28 November 2026 from each project's own pages.

Known traps, from the earlier voice assistant:

- Its default local voices are for non-commercial use only.
- Some speech recognition models have no clear licence.
- The free weather service it uses is for non-commercial use.

## Open questions

- Which of the services the system suggests have a referral programme,
  and on what terms. This is research still to do.
- Which licence our own icons, logo and sounds carry, and how the logo,
  as a mark of the product, sits with the GPLv3. This is for research.
  See [design tokens](design-tokens.md).
- Which speech models and voices have licences that allow selling
  hardware. See [voice](voice/README.md).
