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
  dismiss it. A personal approval that was ignored is the exception,
  see below.
- **Who may approve.** The person the request is for approves it. An
  admin approves for household things. Nobody else does, and not someone
  else at a household device.
- **An approval is not turned into No by time.** It stays until it is
  answered. While the person keeps talking with the assistant that
  asked, the assistant reminds them. There are two kinds of reminder,
  each its own option that can be switched off:
  1. at the end of an answer, every so often and not with every message,
     such as "Hey, I'm still waiting for approval or denial of this
     request";
  2. by itself, when there has been silence for a while or no reply.

  Reminding stops when the conversation stops.
- **A personal approval that is ignored counts silently as No** once the
  conversation stops. A personal approval is one that only the person
  the request is for may give. Any other approval, such as one for
  household things that an admin may give, stays.
- **An answer is final.** Approving, refusing or dismissing settles the
  item. An approval is not reversed from the audit log. See
  [the server design](README.md).

Today an assistant asks before it acts in two cases only, see
[AI providers](ai-providers.md). This file covers how such a question is
kept and answered, whatever asks it.

## Open questions

- Where the two reminder options are set: for the person, for the
  household or for each assistant; how many messages lie between two
  reminders at the end of an answer; and how long the silence lasts
  before the assistant reminds by itself.
- What happens to a personal approval that an assistant asks for outside
  a conversation, such as from work it does in the background: it has no
  conversation whose end could make it No.
