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
- **Which side chooses the bars** is a question below. Either way a
  running timer keeps counting on the tablet without asking again.
- **At most three are shown, the most pressing:** what is running now,
  then the next reminder, then one more.
- **An admin can pin one bar that always shows.** Only an admin may set
  it. A pinned bar takes one of the three places. Whether the pin is set
  for the household or for each device is a question below.
- **Only devices with an idle screen get them,** see
  [protocol](protocol.md).

## Open questions

- What "one more" is: the next alarm, a list count, or the most recent
  notification, and whether a person or an admin chooses the kind.
  Recommendation: the next alarm, and then a list count.
- Whether the server chooses the bars and sends them, or the tablet
  works them out from the data it already follows. Recommendation: the
  server chooses and sends them as small items with the time they apply
  to, so that every tablet follows one rule.
- Whether a pin is set for the household or for each device. A pin for
  each device lets the kitchen tablet pin the shopping list.
  Recommendation: for each device, with a household default.
- Whether a household tablet shows facts that belong to one person, such
  as that person's reminder, and under which of the rules for what a
  household device may say. See
  [notifications and routing](notifications-and-routing.md).
  Recommendation: household things only.
