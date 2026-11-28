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
  dismiss it.
- **An answer is final.** Approving, refusing or dismissing settles the
  item. An approval is not reversed from the audit log. See
  [the server design](README.md).

Today an assistant asks before it acts in two cases only, see
[AI providers](ai-providers.md). This file covers how such a question is
kept and answered, whatever asks it.

## Open questions

- Who may approve what. For example, whether only the person the
  assistant is working for may approve, whether an admin may approve for
  a household assistant, and whether someone else at a household device
  may. Recommendation: the person the request is for, and an admin for
  household things; nobody else.
- After how long an unanswered approval counts as No, if it ever does.
  An approval that stays until answered and one that counts as No after
  a time are two different rules. Recommendation: it stays until
  answered, since an unanswered one stays in Notifications; a time to
  count as No is then a limit the owner sets.
