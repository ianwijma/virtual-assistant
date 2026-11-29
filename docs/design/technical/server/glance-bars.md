# Glance bars

The small facts shown on an idle household tablet. Part of
[the server design](README.md). What the tablet does with them is in
[the household tablet](../clients/household-tablet.md); how they look is
in [the tablet's look](../../visual/tablet.md).

Status: draft.

## Design

- **A glance bar is one fact,** such as a running timer, the next
  reminder, or the number of items on the shopping list. Such facts come
  from [timers](timers.md), reminders and [lists](lists.md). What else
  may be one is a question below.
- **The server manages the bars** and sends them as small items with
  the time they apply to, so that every tablet follows one rule and
  personal things never reach a household device. They can be customised
  per device. A running timer keeps counting on the tablet without asking
  again.
- **At most three are shown, the most pressing:** what is running now,
  then the next reminder, then one more.
- **An admin can pin one bar that always shows.** Only an admin may set
  it. A pinned bar takes one of the three places. The pin is set for
  each device, so that the kitchen tablet can pin the shopping list, and
  the household can set a default, so that it need not be set on each
  device. See [settings](settings.md).
- **A household tablet shows household things only,** such as a running
  timer or the shopping list, and not a fact that belongs to one person,
  such as that person's reminder. This is the rule for what a household
  device may say. See
  [notifications and routing](notifications-and-routing.md).
- **Only devices with an idle screen get them,** see
  [protocol](protocol.md).

## Open questions

- What "one more" is: the next alarm, a list count, or the most recent
  notification, and whether a person or an admin chooses the kind.
  Recommendation: the next alarm, and then a list count.
- What can be customised per device about its glance bars: which kinds it
  shows, their order, or only the pin.
