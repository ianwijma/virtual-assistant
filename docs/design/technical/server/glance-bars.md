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

## How the server picks them

- **The server sends the bars to every connected household device that
  announces an idle screen,** whenever the bars change. It does not
  know when nobody uses the tablet; the tablet shows them while idle.
  The bars last sent to each device are kept in memory, forgotten on
  restart, so a device that connects gets them at once.
- **Each kind gives one bar per fact:** one per alarm or running timer,
  one per urgent item, one per chosen list. The bars fill in the order
  of the device's kinds until there are three. Within the alarms, a
  ringing timer comes first, then the rest by the time they are due. A
  ringing timer with no next due time is ordered by the time it was
  created, oldest first. Urgent items go newest first. A person's
  reminder is never a bar, and neither is a notification of kind Timer:
  the timer already gives its own bar.
- **The pinned bar is placed first.** A pinned kind shows its most
  pressing bar; a pinned list shows that list.
- **The urgent items are the household notifications that need
  attention.** An approval that anyone in the household may answer
  reaches the bars as such a notification.
- **The message** is `glance.bars`, in `crates/protocol/src/glance.rs`.
  Each bar carries its kind, its fact and the time it applies to.

## Open questions

- What fills the last place of the shelf is open in
  [the tablet's look](../../visual/tablet.md). Until it is answered, the
  server fills no place with anything other than the kinds above.
- Is a household reminder (set when nobody was recognised) a glance bar
  when it is due? A person's reminder never is. Suggested answer: yes,
  when it is due it is an urgent item, like any household notification
  that needs attention (decision 1585). Only a person's own reminder is
  left out.
- What time does the bar of a ringing timer carry when the timer has no
  next due time? The message has a `due_at` the tablet counts down from,
  and the timer record holds no time it began to ring. Suggested answer:
  `due_at` is optional on a ringing timer's bar and absent in this case;
  the tablet shows the timer as ringing without a clock. The creation
  time stays the ordering key only.
