# Email

Telling a person that new email has arrived, and acting on it. Part of
[the server design](README.md).

Status: draft. Nothing like this exists in the earlier voice assistant.

## Design

The system is built around new email: it notices that one has arrived,
notifies the person, and lets them act on it. It is not a full email
reader, and it does not mirror a mailbox.

- **New emails are kept for a while,** so that something can be done with
  them. By default the emails of the last week are kept. The person can
  change this.
- **Only the text is kept:** the subject, who it is from and to, the
  date, and the text of the message. Styling, images and attachments are
  not kept and not processed. That an email has attachments is
  remembered, so the person can be told, for example, "this email has
  two attachments". The text is there so that it can be shown
  plainly and so that information can be taken from it.
- **The text can be shown as plain text** on the person's own devices,
  from the notification.
- **The card that shows a new email is drawn** in
  [components](../../visual/components.md#email-card).
- **The email is never shown with its formatting.** To see the real
  thing, the person is pointed to their own email application.
- **What can be done with a new email:**
  - copy a login code it contains. A simple pattern finds the usual
    forms; the AI model is asked only when that finds nothing clear;
  - have it summarised;
  - ask an assistant questions about it;
  - reply to it. The reply is typed, dictated, or drafted by an
    assistant. The final text is always shown or read back to the person,
    and it is sent only after they say so, because an email leaves the
    house under their name and cannot be recalled.
- For anything else, a person opens their own email application.
- **A turn that has read an email is marked.** From then on a tool that
  sends a message, spends money or touches security needs an approval in
  that turn. This is added with this feature in milestone 3. See
  [harness tools](../harness/tools.md#safety-in-a-home).
- **A touch on the notification opens the email card's sheet** on the
  person's own devices. The sheet's last row, "Open in mail", opens the
  person's own mail application. In Thunderbird on Linux it opens the
  exact message, through a `mid:` link; for Gmail on the web it opens the
  exact message through a search link; elsewhere it opens the
  application's inbox. This is assumed until tested on devices.
- **A device that keeps to the least level** shows only "New email". The
  row has no buttons and opens no sheet.
- **An account is connected through IMAP in the first release.** The
  first release supports Gmail and other IMAP providers that accept an
  app password. Outlook.com is not one of them: Microsoft requires its
  own sign-in there, so Outlook.com is not supported in the first
  release. "Sign in with Google" is added after the first release. "Sign in
  with Microsoft" is an idea for later, tracked in
  [issue 12](https://github.com/ianwijma/virtual-assistant/issues/12).
- **For signing in with Google, each household registers its own app**
  with Google, with guided steps, as Home Assistant and Paperless-ngx
  do. The same holds for Microsoft if that idea is taken up.
  A project-wide app is not planned for now: for Gmail
  it needs Google's verification and a yearly security assessment
  (verified from documentation).
- **The credential is kept on the server, in the
  [vault](vault.md).** Devices never hold it.
- The server watches the account. It is always on, so an arriving email
  can be announced even when the desktop is off.
- Each account belongs to one person and is private by default. A
  household account is a household source. See
  [identity and sharing](identity-and-sharing.md).
- **What the notification says is configurable.** There are three
  levels:

  | Level | Example |
  |---|---|
  | The least | "Ian, you have a new email" |
  | With the title | Who it is from and its subject |
  | With a summary | A summary of the content, made by AI |

  The person chooses the level, per account. The fuller levels are shown
  or spoken on their own devices. A household device keeps to the least,
  unless the person allows it to say more. The notification of a
  household mailbox always keeps to the least, because it can reach a
  shared device; the email is opened from it on a person's own device
  (a reading, see To confirm).
- A new email is an event. It becomes a notification that is routed like
  any other. See
  [notifications and routing](notifications-and-routing.md).

## Verified and assumed

Verified on 30 November 2026, from Microsoft's support page: Outlook.com
requires Modern Authentication (OAuth2) for IMAP.

## Open questions

- The Email admin page is not designed. A page built on a reading stays
  in pull request #168 as a placeholder: the household's sending mail
  account, read-only, and how long new emails of the household's accounts
  are kept: 1 day, 1 week (the default), 1 month or 3 months.
  Feedback (owner, 2026-12-09): design it before implementing, using
  existing components and existing views as examples. The page is
  reworked after the design is approved. This is design work for a design
  thread the owner starts.
- Is the kept period of new emails set per mailbox or once for the
  household?
  Suggested answer: per mailbox, 1 week by default, so a person can
  change it for their own account; the admin page can set the same value
  on all household mailboxes.
- When a mailbox is first connected, are the emails already in it
  announced?
  Suggested answer: no. The first check only notes where the mailbox
  stands; only emails that arrive after it are announced. (Same when the
  server finds the mailbox's numbering has been reset, its UIDVALIDITY.)
- Which AI model writes the summary of a new email, and finds a login
  code when the simple pattern finds none? The server watches mailboxes
  in the background, outside any conversation, and has no default model
  for background work. Until this is answered, the summary level shows
  the subject instead of a summary, and only the pattern finds login
  codes. Options: the model of the mailbox owner's own assistant; a
  household model for background work set by the admin; a small local
  model.
- What is the tool that reads an email into a turn called, and what
  does it give the model? The design names the actions (summarise, ask
  about it, draft a reply) but not the tool.
  Suggested answer: one tool, `email_read`, that takes an email id and,
  when left out, reads the person's newest email; it gives the kept
  text: from, to, subject, date, text and the number of attachments.
  Reading it marks the turn.
- Which approval does a marked turn ask before a tool that sends a
  message, spends money or touches security?
  Suggested answer: a personal approval by the person of the turn. A
  tool that asks an admin approval of its own keeps it; a household
  approval, or none, becomes a personal one.
- How long does the mark last?
  Suggested answer: the mark is stored with the conversation entry that
  holds the email's text, in the same save, and every later turn whose
  context still holds that entry is marked too, since the model still
  has the text in front of it.
- When an email's kept period ends, is its text also removed from
  conversations in which an assistant read it?
  Suggested answer: yes. The text in the conversation is replaced by "An
  email that is no longer kept."; the mark that the turn read an email
  stays. The same holds when a mailbox is removed or replaced.
- Who may read, copy a code from and reply to an email of a household
  mailbox?
  Suggested answer: every person of the household, on their own devices;
  its notifications go to the household, routed by the household source
  rules. A reply still needs the personal approval of the person who
  sends it.
- Does the reply tool need the email named, or may it reply to the
  newest email?
  Suggested answer: it needs the email's id. The approval reads back the
  address, subject and text for that email, and the same email is used
  when the reply is sent, so an email that arrives while the approval
  waits cannot change where the reply goes.
- Where does a reply go?
  Suggested answer: to the email's Reply-To address when it has one,
  otherwise to its From address. The approval shows that address.
- Which connection security may a mailbox use?
  Suggested answer: only encrypted connections: IMAP over TLS, and SMTP
  over TLS or STARTTLS. A plain connection is not offered, because the
  app password would travel unencrypted.
- What happens when an admin changes a mailbox's owner, address, IMAP
  server or login name?
  Suggested answer: it counts as another mailbox. Its kept emails are
  deleted (their text leaves conversations too), the inbox is read again
  from where it stands, and a new app password is required. A change of
  level, kept period, ports or sending server keeps everything.
- When an email is no longer kept, is the text it left elsewhere
  removed too: its notification's title and text, and an assistant's
  answer that quoted it?
  Suggested answer: the notification of the email is removed with it,
  at the end of the kept period and when the mailbox is removed or
  replaced. An assistant's own answer stays: it is the assistant's
  words, kept with the conversation like any other answer.

## To confirm

- Reading: "a household device keeps to the least" holds for a household
  mailbox too. Its notification says only "New email", whatever level
  is set, because household notifications can reach a shared device;
  a person opens the email itself from the notification on their own
  device. There is no permission yet to let a household mailbox say
  more.
- Reading: the package's "a login code is copied" is met in this
  package by a test in which the owner's test client asks for the code
  of the new-email notification and writes it to a device clipboard.
  The copy button itself comes with the email card, which the A2UI
  package draws. The code never enters the clipboard history on the
  server.
