# Colour

The colours of the system, in light and dark. Part of
[the visual design](README.md).

Status: agreed. The exact values are in the tokens.

## Design

- **There is a light and a dark form,** and each client follows the
  setting of the device it runs on.
- **Every device has a setting for light and dark:** follow the device,
  always light, always dark, by the time of day, or by the light in the
  room. A phone and a desktop start on "follow the device".
- **A person cannot choose a theme.** The one thing that can be chosen is
  the accent.
- **Text and glass are neutral.** They are greys with no colour of their
  own.
- **Plain surfaces take a tint of the accent.** The base carries 3% of
  the accent's main colour. Each plain panel, such as a list or a page,
  has a soft run from 5% of the main colour at its top left to 5% of the
  second colour at its bottom right. This holds in light and in dark.
  This is "A soft run across each panel" on
  [the tint board](examples/tint-board.html); the whites it came from
  are on [the white board](examples/white-board.html).
- **Dark is a dark grey with a slight tint, not black.** Glass needs
  something behind it, and on black it disappears. Only the low-power
  screen of a tablet is true black.
- **Status colours are the usual ones:** green for success, amber for a
  warning, red for danger. A status is never shown by colour alone; it
  also has an icon or a word.
- **Text is readable on every surface it is on,** glass included: a
  contrast of at least 4.5 to 1 for normal text and 3 to 1 for large
  text, measured against the least favourable backdrop.
- **No colour is avoided, and no check for colour-blindness is made.**
  The design relies on the rule that a status is never shown by colour
  alone.
- **The colours are tokens.** Every client and every
  [described screen](../technical/a2ui.md) takes them from the one set of
  design tokens.
- **The warning about a colour that is hard to read is under the picker,**
  in the place where it otherwise says that text stays readable.
- **The wheel works with a keyboard.** The arrow keys move the handle that
  has the focus. There is no field to type a value in.
- **An accent is chosen in the admin panel and on the device itself,** in
  its settings.
- **A character has no colour to pick.** A person picks a figure and one
  of its kinds, colours or patterns. See
  [assistant visuals](assistant-visuals.md).
- **A new household tablet follows the light in the room,** and the time
  of day where it cannot measure the light.

## The accent

The accent is the one colour for the main action, for selection and for
focus. It also colours our own [backdrop](glass.md).

- **An accent is two colours:** a main colour, and a second colour for
  the backdrop.
- **Seven accents are built in:** Tide, Ember, Aurora, Moss, Blossom,
  Cherry and Graphite. Each is checked for readable text in light and in
  dark. A new household starts with Tide. This is "Tide" on
  [the accent start board](examples/accent-start-board.html).
- **A person can also make their own accent.** Under the built-in
  accents is a grid of pairs of colours that go well together, with a
  button that brings a new set of pairs. A link leads to a free choice:
  one colour wheel with two handles, one for each colour. The wheel sets
  the colour only; how light and how strong it is, is ours to set. These are
  "Pairs that go together" and the wheel of "A two-handle colour wheel"
  on [the accent picker board](examples/accent-picker-board.html).
- **The household and a device can have such an accent too:** a pair, or
  one made with "Make your own", chosen on their own accent pages
  (decision 2102).
- **Blossom and Cherry are "Blossom" and "Cherry" on**
  [the pink and red board](examples/pink-red-board.html). A danger
  button keeps its own red beside Cherry.
- **Text and icons on an own accent are white or near-black,** whichever
  reads better on that colour, chosen for light and for dark each
  (decision 2105). See [tokens](tokens.md#accents).
- **Words drawn in an own accent take a readable form of it,** such as
  the chosen row of the side bar and the chip "2 changes waiting". The
  pairs stay as they are, and there is no new warning (decision 2110).
  The hue stays, and only the lightness changes: darker in light, lighter
  in dark, in small steps, until the word has 4.5 to 1 on the page, on a
  chip and on the chosen row. A colour that already has it is not changed.
- **A colour that makes text hard to read gives a warning, and is
  allowed.** The person can keep it.
- **Choosing an accent shows a quick preview.** In the admin panel, the
  accent of the household is previewed on all four devices: the phone
  app, the tablet, the desktop and the admin panel. The accent of one
  device is previewed on that device only.
- **It can be set in three places,** and a device's own accent wins
  (decision 2101):

| Set on | Applies to | Wins over |
|---|---|---|
| The household | Every device, unless something else is set | Nothing |
| A person | Wherever that person is the one using the device | The household's |
| A device | That device | The signed-in person's and the household's |

- **On a personal device** the device's own accent is shown when it has
  one, also when the person has an accent of their own. A device that
  follows the household shows the person's accent, and the household's
  when the person has none.
- **On a household device** the accent changes to a person's own when an
  assistant recognises their voice, also when the device has an accent of
  its own, and returns to the device's or the
  household's when the conversation ends. An unrecognised voice changes
  nothing.
- **A recognised person is named in a chip.** While the conversation
  lasts, a small chip beside the assistant's name shows the person's
  name.
- **A person is marked by their accent and their photo.** A person can
  upload a photo of themselves. It is shown small and round with a ring
  in their accent, in the chip and wherever the person is marked, such
  as beside an item they added to a shared list. Their name or initial
  is always with it. A person without a photo shows their initial in
  the ring, on a soft fill of their accent.
- **A character has no colour of its own to set.** Its figure is drawn in
  its chosen kind, colour or pattern everywhere, whoever it talks to.
  Nothing is done when the figure's colours and the person's accent are
  alike. Nothing in the interface takes a colour from the figure or the
  assistant; the backdrop and the buttons around it follow the person's
  accent as above. This is "Figure in its own colour, screen in the person's" on
  [the assistant colour board](examples/assistant-colour-board.html),
  with the chip of the design beside it.

The built-in accents, with working names. The values are made with the
tokens.

| Accent | Colour |
|---|---|
| Tide | Blue to teal |
| Ember | Coral to amber |
| Aurora | Violet to cyan |
| Moss | Sage green |
| Blossom | Soft pink to peach |
| Cherry | Clear red to pink |
| Graphite | Neutral: near black in light, near white in dark |

## The parts of the palette

| Part | Used for |
|---|---|
| Backdrop | What is behind the [glass](glass.md) |
| Glass | The tint and the edge of a glass surface |
| Text | Primary, secondary and disabled text, readable on glass |
| Accent | The colour for the main action, for selection and for focus |
| Status | Success, warning and danger |

## Open questions

- A device's own accent is shown also when the signed-in person has an
  accent of their own (decision 2101). Does that hold on a household
  tablet too, when it recognises a person's voice?
  Reading: no. Nobody is signed in on a household tablet, so the
  recognised person's accent still shows there while the conversation
  lasts, also when the tablet has an accent of its own. (To confirm.)
- Do the built-in accents take a readable form for words too, as an own
  accent does (decision 2110)? They have 4.5 to 1 on the page, but Tide,
  Ember, Blossom and Cherry have about 4.2 on the chosen row in light,
  and Cherry 4.4 in dark. Options: (a) the same rule for the built-in
  accents: those words get a little darker or lighter; (b) leave them as
  they are. Built for now: (b).

