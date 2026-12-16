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
- **The Copy code button is real, in the desktop app.** It is built in
  the package New-email notifications, not left to the package that
  draws the composed cards. It asks the server for the code of the
  notification (`email.login_code.get`) and writes it to the device's
  clipboard. The code never enters the clipboard history on the server.
- **The kept period is set per mailbox,** 1 week by default, so a person
  can change it for their own account. The admin page can set the same
  value on all household mailboxes.
- **A mailbox that is first connected announces nothing that is already
  in it.** The first check only notes where the mailbox stands; only
  emails that arrive after it are announced. The same holds when the
  server finds that the mailbox's numbering was reset (its UIDVALIDITY).
- **Only encrypted connections:** IMAP over TLS, and SMTP over TLS or
  STARTTLS. A plain connection is not offered, because the app password
  would travel unencrypted.
- **A change of a mailbox's owner, address, IMAP server or login name
  makes it another mailbox.** Its kept emails are deleted, the inbox is
  read again from where it stands, and a new app password is required. A
  change of level, kept period, ports or sending server keeps everything.
- **When an email is no longer kept,** at the end of its kept period or
  when its mailbox is removed or replaced, its notification is removed
  with it. The text an assistant read into a conversation stays there
  after the kept period, and so does an assistant's answer that quoted
  it: both are part of the conversation.
- **A household mailbox is the household's.** Every person of the
  household may read its emails, copy a code from them and reply to them,
  on their own devices. Its notifications go to the household, routed by
  the household source rules. A reply still needs the personal approval
  of the person who sends it.

### The assistant's email tools

- **`email_read`** reads one kept email into the turn: the one named by
  its id, or the person's newest when no id is given. It gives from, to,
  subject, date, text and the number of attachments.
- **`email_search`** searches the person's own mailboxes and the
  household's, so an assistant can answer questions about a person's
  email. It takes query words, and optionally a sender and a date range.
  It searches the kept emails first. Only when nothing is found there does
  it search the inbox at the mail provider, over IMAP. A kept email it
  finds comes with its id, so `email_read` reads it whole. An email found
  at the provider comes with its text in the search result and is not
  kept (a suggested answer, see the open questions). The search at the
  provider never changes a read flag, never moves the place the watch has
  reached, and sends the query words only as quoted IMAP strings. It has
  limits on time, on the number of emails and on the size of each text.
- **`email_reply`** replies to one kept email, named by its id. The
  approval reads back the address, subject and text for that email, and
  the same email is used when the reply is sent, so an email that arrives
  while the approval waits cannot change where the reply goes. A reply
  goes to the email's Reply-To address when it has one, otherwise to its
  From address, and the approval shows that address.
- **A turn that has read an email is marked,** by `email_read` and by
  `email_search` alike. From then on a tool that sends a message, spends
  money or touches security needs a personal approval by the person of
  the turn. A tool that asks an admin approval of its own keeps it; a
  household approval, or none, becomes a personal one. The mark is
  stored with the conversation entry that holds the email's text, in the
  same save, and every later turn whose context still holds that entry is
  marked too. This is added with this feature in milestone 3. See
  [harness tools](../harness/tools.md#safety-in-a-home).

### The household model for background work

- **The admin sets one household model for background work:** a provider
  and a model, checked like an assistant's model. It writes the summary of
  a new email and finds a login code when the simple pattern finds none.
  It is kept in a table of its own, shaped so that later background work
  can have a row of its own.
- **Until the admin sets it, no email text goes to an AI.** The summary
  level then shows the subject, and only the pattern finds login codes.
  The same holds when the model fails or takes too long.
- **The email text is given to the model as data in the prompt,** with no
  tools, and with limits on time and on the length of the answer. A login
  code the model gives is used only when it appears in the email.
- The server part is built in New-email notifications: the stored
  setting, the admin messages to set, clear and read it, and its use for
  summaries and login codes. The control on an admin page comes later,
  after a design.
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
  household mailbox always keeps to the least ("New email"), whatever
  level is set, because it can reach a shared device; the email is opened
  from it on a person's own device. There is no permission yet to let a
  household mailbox say more.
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
- The household model for background work has no control on an admin
  page yet. The server keeps it and has the admin messages to set, clear
  and read it. This is design work for a design thread the owner starts.
- Is an email that `email_search` finds at the mail provider kept?
  Suggested answer: no. Its text goes into the turn as the search result
  only, and stays in the conversation like any email an assistant read;
  it is not stored with the kept emails and makes no notification.
- May an assistant reply to an email that `email_search` found at the
  mail provider?
  Suggested answer: not in the first release. A reply names a kept email
  by its id; for an older email the person replies from their own mail
  application.
- What does the search at the mail provider look in, and how much does
  it bring back?
  Suggested answer: the inbox only, as the watch does; at most the five
  newest emails that match, each text cut at 8,000 characters, and at
  most 30 seconds per mailbox. A search with letters outside plain ASCII
  is not sent to the provider at all, because the IMAP client sends only
  quoted strings, which hold ASCII, and leaving a word out would make the
  search wider than asked.
