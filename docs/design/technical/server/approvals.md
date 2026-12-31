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
  The server sends that card into the chat itself; an assistant cannot
  make or change it. A card that an assistant composed to look like one
  approves nothing, and no mark tells the two apart.
  It is also an item in Notifications from the moment it is asked.
- **It stays until it is answered, dismissed or runs out.** When the card
  closes, the item stays in Notifications under needs attention. A person
  can answer it there, from any of their devices, or dismiss it. One
  asked in a conversation runs out once the conversation stops; one from
  background work does not, see below.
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

  Nobody else approves. A personal approval is never answered on a
  household device, also not by the person it is for while the device
  recognises them: they answer it on a device of their own (decision
  2200). The assistant says to approve it there. When the person has no
  device of their own, it says at once that it cannot do this, and why,
  and nothing is asked (decision 2208).

  A personal approval or question, also an admin's copy of an admin
  matter, never reaches someone who may not answer it (decision 1740). A
  routing rule that hands it to another person, or names another
  person's device, does not apply to it: it is not forwarded at all, not
  even as "an approval waits". When the rules leave none of the person's
  own devices, it goes to their phone, as the fallback. Someone without
  a phone gets it, with its sound, on every device of their own, such as
  a tablet, unless a rule names one of them. When the server cannot tell
  whose a device is, for example because the device list
  cannot be read, nothing of it goes to that device: the delivery waits
  and is tried again, so it still reaches its owner once the lookup
  works.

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
  inside a conversation arrives on the device the person is talking to. A
  personal one asked on a household device arrives on the person's own
  devices instead, and what comes of it goes back to the household device
  only while that person's chip still shows there.
  One asked from background work, such as a scheduled task or anything
  that does not come from a conversation, arrives on the person's own
  devices: their desktop client and their phone. The background
  work is blocked while the approval waits.
- **An approval from background work does not run out by itself.** It
  stays until someone accepts or declines it, unless the work that asks
  gave a time by which it needs the answer. If no answer comes in that time, the request
  is marked as expired. It stays visible as expired in Notifications, in
  the settled section, so the person knows it was asked and ran out.
- **A request that no assistant asked does not run out either,** such as
  a new device that waits to join. It waits until an admin answers.
- **The assistant reminds.** While the person keeps talking with the
  assistant that asked, the assistant reminds them. There are two kinds of reminder, each its own setting of the
  person, true or false and on by default: `approval_reminder_after_answers`
  and `approval_reminder_on_silence`.
  1. at the end of an answer, every so often and not with every message.
     It comes at the end of the third answer after the turn that asked,
     and then after every third answer;
  2. by itself, when there has been silence for a while or no reply. It
     starts from 30 seconds of silence, counted from the end of the
     turn that asked.

  The turn that asked is not counted as an answer. When either reminder
  is given, both counters start again. The numbers are settled while
  building. Reminding stops when the conversation stops.

  - **The words are fixed.** A reminder for an approval says "Hey, I'm
    still waiting for approval or denial of this request." and one for a
    question says "Hey, I'm still waiting for your answer to my
    question." The model does not write it.
  - **A reminder is saved in the conversation's history** as an assistant
    line, without moving the conversation's last-active time, so it does
    not keep the conversation alive.
  - **The reminder at the end of every third answer is its own new
    assistant line,** saved as its own entry in the history, the same as
    the silence reminder.
  - **Every turn that asks restarts the counting.** When an approval or
    question is asked while another is still waiting, the reminder
    counting starts again after that turn, for the count of answers and
    for the 30 seconds of silence. An approval asked in a turn that then
    fails is reminded about as well.
  - **The reminder after silence shows as a new assistant line** on the
    device, with the next line number, and is not added to the last line.
  - **It goes to the device of the person's latest turn** in that
    conversation.
  - **A person is reminded only about what they may answer,** among the
    approvals and questions asked in this conversation: personal and
    household ones always, admin ones only when the person is an admin.
  - **The counts are stored** in the table `approval_reminder_counters`
    (`conversation_id`, `answers_since_reminder`, `last_activity_at`), in
    the approvals part's own migrations. They survive a restart.
- **An approval asked in a conversation runs out once the conversation
  stops,** whatever its kind. A personal one counts silently as No. A
  household or admin one is marked as expired and stays visible in the
  settled section. No turn starts for either: the conversation is over.
- **A conversation counts as stopped two minutes after its last
  entry.** The two minutes are fixed, not a setting, and no longer tied
  to how long the assistant remembers a conversation. This is the moment
  its unanswered approvals run out, also when the conversation was closed
  before. An approval always waits at least two minutes from the moment it
  was asked, also when the assistant is still working and saves nothing
  meanwhile. An answer that comes later is refused, also from a device that
  was offline. The item changes to expired within a few seconds. Of an
  answer and the end of the time, or of two admins who answer together,
  the first that is stored stands. A closed conversation gets no reminder: its approvals wait in
  Notifications.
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
- **An approval for a tool without a read-back of its own shows label and
  value rows, never raw JSON** (decisions 1730 and 1731). This is design
  A, "Label and value rows", of the
  [approval view](../../visual/components.md#approval-view). A tool with
  a read-back, such as an email reply, keeps its own text.
  - **The approval carries the view as separate fields.** The item in
    Notifications has `approval_view`: the name of the assistant that
    asks (`assistant_name`), the tool's technical name (`tool_name`), its
    description (`tool_description`) and a list of `rows`. Each row has
    a `label`, `label_is_exact_name` and its `values`; each value has a
    `value_kind`, `text` or `placeholder`, and its `value_text`. A
    device draws it; it does not read JSON.
  - **The view starts with who asks,** "Juno asks", above the heading,
    as in the approved picture. **The heading is the tool's
    description** as the tool gives it.
  - **The rows come from the arguments,** one per value, in the order
    the model gave them. The label is the argument's name made readable:
    "send_at" and "sendAt" become "Send at". A nested value gives one
    row per inner value, the names joined with " · " ("Address · City").
    A list of plain values is one row with one value per item, a line
    each. A list that holds objects or lists gives numbered rows
    ("Items 2 · Name"). Nothing is left out.
  - **A value without text is a placeholder word,** marked as such: a
    missing value is "Not given", an empty text "Empty", a text of only
    spaces "Only spaces", an empty list "None", true and false "Yes" and
    "No". A device draws a placeholder unlike a text value, so the text
    "Empty" is never taken for an empty value.
  - **Hidden characters give a warning line.** When a value or a name
    holds an invisible or direction-changing character, such as a
    zero-width space or a right-to-left override, the text looks normal
    and one line under the row's values says "This text holds hidden
    characters." The hidden characters are left out of the text that is
    drawn or spoken, and the line is one per row (decision 1736). An
    ordinary joiner gives no warning and stays: a zero width
    joiner or non-joiner between two parts of an emoji, as in 👩‍💻, or
    between two letters (or a letter and a virama) of Arabic, Persian,
    Syriac or an Indic script, as in "می‌روم". Next to anything else,
    such as a digit (also an Arabic-Indic one), a space or a letter of
    another kind, it is hidden and gives the warning: one warning too
    many beats one too few, so "Tablet ١‌٢" never passes for "Tablet
    ١٢". Each value and label keeps its own text direction, so one
    cannot turn the text around it.
  - **Two names that read the same show their exact names.** When two
    labels would read the same, apart from case and hidden characters,
    as "person" and "Person", both rows show the exact name, case kept,
    and `label_is_exact_name` is set. A device draws an exact name as
    written, in the code type, not in capitals. The exact name of a
    nested value is its path: a nested name after a dot, a place in a
    list in brackets, and a name with anything but letters, digits, `_`
    and `-` in quotes, so `address.city` (nested) and `"address · city"`
    never read the same. A hidden character in an exact name is written
    out, as `"tag\u{200B}"`, and the row gets the warning line.
  - **"Show more" turns into "Show less"** once a long value is open.
  - **The text has the same values as plain lines.** The item's title,
    which is spoken or shown where the view is not drawn, says "Juno
    asks to use notifications.send:" and then one line per row, such as
    "To: Sam". No JSON goes into it. A placeholder word is in brackets,
    "Query: (Empty)". A text that could be taken for one, or that starts
    or ends with a space, says so in words: `Query: the text "Empty"`.
    A row with hidden characters ends with the line "This text holds
    hidden characters." The second line of a value, and each further
    value of a list, starts with two spaces, so no line in a value can
    pass for a row of its own. A row of more than one line ends with the
    line "(End)" (decision 1736), and a text with a line that
    starts with a bracket is said in words, so it cannot pass for that
    end.
  - **In the desktop launcher** the view fills the read view, under the
    launcher's own head. Where a device shows the plain lines instead,
    it keeps their line breaks and spaces.
  - **What is approved is what runs.** Before a call asks, the gateway
    checks its arguments against the tool's parameters: an unknown name,
    a value of the wrong type or out of range is refused, and the model
    reads why. A left-out argument with a default gets the default
    written in, so the approval shows "Limit: 10" and the tool runs with
    10. The approval keeps these checked arguments, and they are what
    runs. A whole number such as `10.0` counts as the integer 10, and a
    text that differs from an allowed value only in case, as "Mon",
    gets the allowed spelling; a refused value names the allowed ones.
    An object with named parameters is closed unless
    `additionalProperties` opens it, and a parameter whose type allows
    null keeps an explicit null. A person or device name that two share
    finds neither, so the send fails instead of picking one, and the
    model is told to ask which one is meant. A device id wins over a
    device name. A tool can settle its names before the approval is
    asked: sharing a list keeps the ids of the list and the person, shows
    what those are, and runs with them, so a name that changes hands
    before the answer shares nothing with somebody else.
  - **The description is kept with the waiting tool call** in
    `approval_waiting_tool_calls.tool_description`; the rows are made
    again from the kept arguments. The item keeps its view in
    `notification_approval_views`, `notification_approval_view_rows` and
    `notification_approval_view_values`, so it survives a restart. The
    assistant's name is the one it had when it asked, kept in
    `approval_waiting_tool_calls.asking_assistant_name`, so an item
    posted after a restart has the same head line. When no name is
    known the head line says "The assistant asks".
  - **A household device never gets the view of a personal item,** in
    the same way as it never learns of a personal approval.
- **An answer is final.** Approving, refusing or dismissing settles the
  item. An approval is not reversed from the audit log. See
  [the server design](README.md).

Today an assistant asks before it acts in two cases: searching the
clipboard, and sending an email, a reply or a new one (decision 2819). See
[AI providers](ai-providers.md). A third is added with the email feature
in milestone 3 (decision 983): a turn that has read something from
outside the house, such as an email, needs an approval before a tool
that sends a message, spends money or touches security. Making a feedback
report is none of these (decision 2823). Searching the
clipboard with `clipboard_search` follows the same rule as `email_read`,
see [clipboard](clipboard.md). This file covers how such a question is
kept and answered, whatever asks it.

## Approvals in a vendor turn

A turn that Claude Code or Codex runs for the assistant (a vendor turn)
cannot make the "one more request without tools" of decision 1225. For
now, a tool call in a vendor turn that needs an approval is answered with
an error and does not run. The real flow (a card, then a new vendor turn
that runs the waiting tool first) is built right after, in a pull request
of its own.

## Open questions

- Does the assistant say something when an approval for the household or an
  admin runs out with its conversation?
  Reading: no. It shows as expired in Notifications, and no turn starts in
  a conversation that is over. (To confirm.)
