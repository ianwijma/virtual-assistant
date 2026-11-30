# Glance bars

The small facts shown on an idle household tablet. Part of
[the server design](README.md). What the tablet does with them is in
[the household tablet](../clients/household-tablet.md); how they look is
in [the tablet's look](../../visual/tablet.md).

Status: draft.

## Design

- **A glance bar is one fact worth a glance,** such as an alarm, a
  running timer, or an item that needs attention. There are three kinds:
  1. **Alarms come first.** An alarm or a running timer, from
     [timers](timers.md).
  2. **Urgent items** are shown too: approvals, and notifications that
     need attention. An approval for an admin matter is never shown on
     a household device, see [approvals](approvals.md).
  3. **Lists are not shown unless chosen.** A tablet can be given one or
     two chosen [lists](lists.md): the office tablet a to-do list, the
     kitchen tablet the shopping list. The choice is made for each
     tablet, in settings. Any recognised member of the household may
     also change them by voice, see below.
- **A tablet shows the alarm bar and the bar of urgent items by
  default,** and list bars are added for each tablet.
- **Any recognised household member may change by voice** which lists
  a tablet shows on its glance bars. A guest may not. Only household
  lists can be chosen, never a person's own. The choice can also be
  changed in settings.
- **The server manages the bars** and sends them as small items with
  the time they apply to, so that every tablet follows one rule and
  personal things never reach a household device. A running timer keeps
  counting on the tablet without asking again.
- **Each device sets which kinds of bar it shows, their order and the
  pinned bar.** See [settings](settings.md).
- **At most three are shown, the most pressing:** alarms first, then
  urgent items, then the chosen lists.
- **An admin can pin one bar that always shows.** Only an admin may set
  it. A pinned bar takes one of the three places. The pin is set for
  each device, so that the kitchen tablet can pin the shopping list, and
  the household can set a default, so that it need not be set on each
  device. See [settings](settings.md).
- **A household tablet's idle screen shows household things only,** such
  as a running timer or the shopping list, and not a fact that belongs to
  one person, such as that person's reminder. A person's own data is
  shown only when that person asks, see
  [assistants](../voice/assistants.md). This is the rule for what a
  household device may say unprompted. See
  [notifications and routing](notifications-and-routing.md).
- **Only devices with an idle screen get them,** see
  [protocol](protocol.md).

## Open questions

None at the moment.
