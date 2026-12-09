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
  personal matter. The person a personal approval is for may answer it at
  a household device only at the device it was asked on, in a
  conversation with them. Otherwise they answer it only from their own
  devices. A household or admin approval stays until it is answered.

  A household tablet's Overview shows only the household approvals, which
  anyone in the household may answer. A personal approval is not shown
  there, not even by name, although a household device may say who other
  personal notifications are for. See
  [notifications and routing](notifications-and-routing.md#household-devices).
- **The tool that asks states the kind,** and the server may only make
  it stricter. The server always makes an approval an admin matter when
  it touches devices, people, roles or server settings, whatever the
  tool says.
- **Where it arrives depends on where it was asked.** An approval asked
  inside a conversation arrives on the device the person is talking to.
  One asked from background work, such as a scheduled task or anything
  that does not come from a conversation, arrives on the person's own
  devices: their desktop client and their phone. It stays until it is
  answered, and the background work is blocked until then.
- **A time-sensitive approval can expire.** The work that asks may give
  a time by which it needs the answer. Without one the approval never
  expires, and there is no general time. If no answer comes in time, the
  request is marked as expired. It stays visible as expired in Notifications, in the settled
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
- **A conversation counts as stopped when the assistant's memory of it
  runs out.** That is two minutes after its last entry by default (the
  setting "How long a conversation is remembered"). From then on the
  next request starts a new conversation. This is the moment an ignored
  personal approval counts as No and the reminders stop.
- **A tool that needs an approval is not run until the approval is
  given.** The assistant asks first. The answer can come at once or
  later, and when it comes the assistant runs the tool.
- **A tool says that it needs an approval.** Its description states
  that, and of which kind. The gateway does not run such a call: it asks,
  and the turn ends. The device answers through Notifications with an
  approve or refuse action on the item. A question is answered with a
  reply. See [the tool gateway](../harness/tools.md).
- **A tool that needs an approval ends the turn.** The assistant says
  that it has asked, and the turn ends. The answer starts a new turn.
  When the approval is given, the assistant runs the tool in that turn.
  When it is refused or expires, the tool is not run. A turn does not
  stay open for an approval. See
  [the harness core](../harness/core.md).
- **How the turn says it has asked.** When a tool needs an approval,
  the assistant says that it has asked in its own words, in one more
  request to the model without tools, and then the turn ends. The turn
  that the answer starts tells the model the outcome (approved,
  refused, dismissed, expired or counted as no) in a note that is not
  kept in the conversation. When it was approved, the server runs the
  waiting tool first and the assistant answers with its result.
- **An approved step survives a restart.** The step that starts the turn
  after an answer is kept until the tool has finished, and it runs again
  after a restart. Nothing approved is lost; a tool that was halfway may
  run twice.
- **An approval whose turn can never start is settled as not run.** When
  the turn of an approved tool cannot start any more, because the device
  it was asked on was revoked or the assistant or the person was removed,
  the kept step is closed and nothing runs. The person gets a
  notification that the approved action did not happen, unless the person
  was removed: then it is only closed.
- **An admin approval asked in a member's conversation goes to every
  admin** as a notification. The first answer settles it. It expires
  like the other kinds. The person who asked only sees that it is
  waiting. It is never shown on a household device.
- **A tool says that it touches admin matters** in its own description,
  next to "needs an approval": devices, people, roles or server
  settings. The gateway reads it, and the server then makes the approval
  an admin matter.
- **An answer is final.** Approving, refusing or dismissing settles the
  item. An approval is not reversed from the audit log. See
  [the server design](README.md).

Today an assistant asks before it acts in two cases, see
[AI providers](ai-providers.md). A third is added with the email feature
in milestone 3 (decision 983): a turn that has read something from
outside the house, such as an email, needs an approval before a tool
that sends a message, spends money or touches security. This file covers how such a question is
kept and answered, whatever asks it.

## Open questions

- Approval reminders: where is the count of answers kept, and what
  happens to it after a restart? Either in memory only, so a restart
  starts counting again from the approvals still waiting in
  conversations that have not stopped. Or in a new table of its own, one
  row per conversation.
  Suggested answer: in memory only. A reminder is sent and forgotten, a
  conversation lives about 2 minutes, and the core already says "memory
  only".
- Approval reminders: which settings are stored, and are they on or off
  at first? Either two settings, "after answers" and "on silence"
  (`approval_reminder_after_answers`, `approval_reminder_on_silence`),
  each a person's own on/off switch, on at first. Or the same two,
  off at first. Or one setting `approval_reminders` holding both
  switches.
  Suggested answer: two settings, on at first. It matches the two
  separate options in the settings design and the default in the core.
- Approval reminders: what words does a reminder use? Either a fixed
  sentence, "Hey, I'm still waiting for approval or denial of this
  request." and, for a question, "Hey, I'm still waiting for your answer
  to my question." Or the model writes it, in one extra request without
  tools. Or a fixed sentence that names the request.
  Suggested answer: the fixed sentence. The design gives this example,
  and it costs no model call every 30 seconds.
- Approval reminders: is a reminder kept in the conversation's history?
  Either no: it is shown on the device only, not saved, and does not keep
  the conversation alive. Or yes: saved as an assistant entry, without
  moving the time of last activity.
  Suggested answer: no. Saving it would restart the 2 minutes of memory
  each time, so reminding would never stop, and it breaks the order of
  person and assistant turns.
- Approval reminders: where does the reminder after silence show? Either
  added to the assistant's last line on the device. Or as a new assistant
  line. Or as a new kind of message, which needs a separate protocol pull
  request first.
  Suggested answer: added to the last line. It needs no protocol change,
  and it does not clash with the next line number while a reminder is not
  saved. A preview is made if the owner wants to see it.
- Approval reminders: which device gets the reminder after silence?
  Either the device of the person's latest turn in that conversation, or
  the device the approval was asked on.
  Suggested answer: the device of the latest turn. Reminders go while the
  person keeps talking, and the conversation follows the person, not one
  device.
- Approval reminders: when does counting start? Either from the end of
  the turn that asked: that answer is not counted, the reminder comes at
  the end of the third answer after it, and silence is counted from that
  end too. Or the answer of the asking turn counts as the first.
  Suggested answer: from the end of the asking turn. "Every third
  answer" reads as answers after the asking.
- Approval reminders: which waiting items does a reminder cover? Either
  the approvals and questions asked in this conversation that the person
  in it may answer (personal and household always, admin only when the
  person is an admin). Or every waiting approval of the conversation, of
  any kind. Or only yes/no approvals, not questions.
  Suggested answer: the ones the person may answer. An admin approval in
  a member's conversation goes to the admins, and reminding a member who
  cannot answer it is noise.
