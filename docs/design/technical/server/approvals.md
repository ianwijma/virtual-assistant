# Approvals and questions from an assistant

A question that an assistant asks a person, and a yes or no that it needs
before it acts. Part of [the server design](README.md).

Status: draft.

## Design

- **An approval is a question to approve,** with the answers yes and no.
  A question from an assistant is a question with an answer to type or
  say. Both are items in
  [Notifications](notifications-and-routing.md) that need an answer.
- **It is shown where the person is.** On a device in a conversation it
  is a card on the stage, see [components](../../visual/components.md).
  It is also an item in Notifications from the moment it is asked.
- **It stays until it is answered or dismissed.** When the conversation
  ends or the card closes, the item stays in Notifications under needs
  attention. A person can answer it there, from any of their devices, or
  dismiss it. A personal approval that was ignored in a conversation is
  the exception, see below.
- **There are three kinds, by the matter they are about.** Who may give
  an approval follows the kind:
  1. **A personal matter:** only the person the request is for may
     approve.
  2. **A household matter that is not important,** such as adding
     something to a household list that needs approval: anyone in the
     household may approve.
  3. **An admin matter,** such as a device, an admin setting or something
     an admin must change: only an admin may approve. Such an approval is
     never shown or asked on a household device.

  Nobody else approves, and not someone else at a household device for a
  personal matter. A household or admin approval stays until it is
  answered.
- **Where it arrives depends on where it was asked.** An approval asked
  inside a conversation arrives on the device the person is talking to.
  One asked from background work, such as a scheduled task or anything
  that does not come from a conversation, arrives on the person's own
  devices: their desktop client and their phone. It stays until it is
  answered, and the background work is blocked until then.
- **A time-sensitive approval can expire.** If the work is time
  sensitive and no answer comes in time, the request is marked as
  expired. It stays visible as expired in Notifications, in the settled
  section, so the person knows it was asked and ran out.
- **An approval is not turned into No by time.** It stays until it is
  answered, except as the two rules above and below say. While the person
  keeps talking with the assistant that asked, the assistant reminds
  them. There are two kinds of reminder, each its own option that can be
  switched off, and both set for each person:
  1. at the end of an answer, every so often and not with every message,
     such as "Hey, I'm still waiting for approval or denial of this
     request". It starts from the end of every third answer;
  2. by itself, when there has been silence for a while or no reply. It
     starts from 30 seconds of silence.

  When either reminder is given, both counters start again. The numbers
  are settled while building. Reminding stops when the conversation
  stops.
- **A personal approval asked in a conversation that is ignored counts
  silently as No** once the conversation stops. A personal approval is
  one that only the person the request is for may give. A household or
  admin approval, and a personal approval from background work, stays.
- **An answer is final.** Approving, refusing or dismissing settles the
  item. An approval is not reversed from the audit log. See
  [the server design](README.md).

Today an assistant asks before it acts in two cases only, see
[AI providers](ai-providers.md). This file covers how such a question is
kept and answered, whatever asks it.

## Open questions

- Which approvals are household matters and which are admin matters, and
  who says so: the tool that asks, or a rule on the server.
- Which background work counts as time sensitive, and who sets the time
  after which its approval expires.
