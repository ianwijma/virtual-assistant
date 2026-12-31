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
  - reply to it. On the email card, Reply, Summarise and Ask a
    question open Chat with the assistant last used there. Summarise is
    sent at once; the other two wait for the person's words. After Reply
    or Ask a question, a small row with the mail icon, the sender and the
    subject stands just above the chat bar, with a cross to drop it. The
    bar's own hint does not change.
    A reply goes through the tool `email_reply` with its approval. The
    reply is typed, dictated, or drafted by an
    assistant. The final text is always shown or read back to the person,
    and it is sent only after they say so, because an email leaves the
    house under their name and cannot be recalled.
- **An assistant can send a new email to a person of the household**
  (decision 2819). It reads the address, the subject and the text back, and
  sends only after approval. Addresses outside the household come later.
- For anything else, a person opens their own email application.
- **The Copy code button is real, in the desktop app.** It is built in
  the package New-email notifications, not left to the package that
  draws the composed cards. It asks the server for the code of the
  notification (`email.login_code.get`) and writes it to the device's
  clipboard. The code never enters the clipboard history on the server.
  How it is built:
  - The notification says only that the email holds a code
    (`has_login_code`), never the code. The server sets it for a
    person's own mailbox, and keeps it in the table
    `notification_login_code_marks`. A household mailbox's "New email"
    row never has it, and the copy a household device gets has it
    cleared, so a shared device shows no button.
  - **When it is known that an email holds a code:** when the email
    arrives, for a person's own mailbox at the title or summary level.
    The pattern goes first, then the household model for background work
    when the pattern finds nothing clear. **There is one check, never
    repeated:** a model that does not answer within its time limit (30
    seconds, counted from when its turn comes) means no Copy code. The
    model takes the emails one by one, in order, never two at the same
    time. Each notification goes out as soon as its own checks are done,
    so an email that needs no model does not wait for those that do. The
    mailboxes are looked at side by side, so a mailbox whose emails need
    no model is not held back by another mailbox's model work.
  - **The code is kept with the email.** The code found is stored with
    the kept email (table `email_login_codes`) before the notification
    that offers it is sent, so the first touch finds it. A retry of a
    notification that was not noted as posted uses the saved code and
    asks no model again. It goes when the email goes, and is never
    logged. A touch of the button only looks it up: no AI is asked, so
    background work can never make it wait.
  - **The shape of a code that can be copied,** for the pattern and for
    the model alike: letters and digits joined, 4 to 10 characters, and
    either all digits or at least as many digits as letters. So 482913,
    G-482913 and 7KX2P9 are codes, and a marketing word such as SAVE-20
    is not. The summary check below is apart from this.
  - **The model's answer is checked.** It counts only when it has the
    shape of a code and stands in the email as one whole word (in its
    groups or not). Any other answer, "NONE" or "no code" in whatever
    words, is no code.
  - **A summary never shows the code.** Right before the notification is
    made, the very text it shows at the summary level (the AI's summary,
    or the subject in its place) goes through one check. When the email
    has a code, or its check did not finish, any word that looks like a
    code (4 to 8 digits, or 6 to 8 capitals and digits), with its groups
    joined or each group on its own, hides the text; so does the email's
    own code in any grouping. When the email has no code, such a word
    hides it only with code wording in the text. A hidden text becomes
    "An email with a login code". The model is also told never to repeat
    a code.
  - **The pattern takes a code in groups only after explicit code
    wording,** such as "verification code" or "login code". After a bare
    "code:" or "code is" the groups may be a date, a sort code or a phone
    number, so the pattern gives no code and the AI decides.
  - **Where it shows:** on the email's row in the Overview, as the email
    card draws it. The card at the top right keeps no buttons (decision
    601), so it gets no Copy code.
  - **After a touch** the button shows a tick before the word "Copied"
    for 1.6 seconds, as long as the copy button of a field shows its
    tick, then "Copy code" again. A connection that drops, or an answer
    that does not come within 20 seconds, ends the wait with the app's
    own words "Cannot reach home right now". A row that goes away while
    the server answers puts nothing on the clipboard.
  - **When the code is gone,** for example after the kept period, a red
    banner above the Overview says for 4 seconds "The code is gone: the
    email is no longer kept.", as the clipboard launcher tells a failed
    action. A copy that fails on the device says "Could not put it on the
    clipboard.", the launcher's own words.
  - The device writes the code with `clipboard.device_write_secret`. It
    is marked as a password manager marks its copy
    (`x-kde-passwordManagerHint`), so the desktop's clipboard managers
    skip it. This app's own watcher never keeps it: the write notes the
    text under the same lock as the clipboard, and each read of the
    watcher says whether the text it read is one the app wrote. Several
    codes copied in a row all stay out; once the watcher reads other text
    the notes are let go, so a person's own copy counts as usual. A
    write that fails leaves the notes as they were. The code enters no
    history on the device or the server, and is never logged.
  - **A code written in groups,** such as "4927-8163" or "492 781", is
    copied as digits only, as a person types it into a code field. Groups
    that make no code together give no code from the pattern, never half
    of one.
  - **At the title level the row shows the subject as it is,** also when
    the subject holds the code, because the person chose that level.
  - Built now: the small primary Copy code on the email's row in the
    Overview. The rest of the email card (Reply, the sheet, Summarise,
    Ask a question, Open in mail) and the card an assistant composes
    are drawn by Cards an assistant composes, which uses this button.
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
- **A new Gmail mailbox is tried before it is saved** (decision 2567). With
  `email.sign_in.try` the server signs in to both servers with what was
  typed and out again, within 20 seconds. It stores nothing, and reads and
  sends no mail. `email.sign_in.tried` says that it works, that a server
  refused it, or that one could not be reached. Only what works is saved.
  Other providers are saved without a try.
- **A change of a mailbox's owner, address, IMAP server or login name
  makes it another mailbox.** Its kept emails are deleted, the inbox is
  read again from where it stands, and a new app password is required. A
  change of level, kept period, ports or sending server keeps everything.
- **When an email is no longer kept,** at the end of its kept period or
  when its mailbox is removed or replaced, its notification is removed
  with it. The text an assistant read into a conversation stays there
  after the kept period, and so does an assistant's answer that quoted
  it: both are part of the conversation. The removal is noted in the same
  save that deletes the email, and the watch tries it again on its next
  round until it is done, also after a restart.
- **A text the mail server fails to give for a while is not lost.** A
  time limit, an error or no answer for the email is a passing failure:
  the email is not kept yet, the watch's place stays before it, and the
  next look tries it again. After three failed looks it is kept without
  its text, so a short outage costs no text and one email holds the
  emails after it back for at most two looks. An answer without any text
  is a lasting failure: the email is kept at once without its text. An
  email kept without its text gets the text, under the same email id,
  when a later fetch has it, for example a search at the mail provider. A
  search does not keep an email whose text failed for a while.
- **A household mailbox is the household's.** Every person of the
  household may read its emails, copy a code from them and reply to them,
  on their own devices. Its notifications go to the household, routed by
  the household source rules. A reply an assistant writes still needs the
  personal approval of the person who sends it. After a reply in a
  person's own words the notification says who replied, such as "Bob
  replied", and never the words, as it can reach a shared device.

### A reply in the person's own words

In the desktop launcher a person replies to an email from its
notification, in their own words (decision 2311). No assistant takes part.

- **Enter does not send yet.** It shows the address, the subject and the
  text once more, with Send and Change. Only Send sends it. That is the
  person's yes, so no approval follows. Each address has a line of its own.
  One with hidden characters is refused, as it can look like another one.
- **Who may:** whoever may open the email from that notification, on a
  device of their own. For a household mailbox that is every person. A
  household device never can.
- **The server sends it from the mailbox the email came to,** to the
  address that was shown. When that address is no longer the email's,
  nothing is sent.
- **The notification counts as answered only once the mail server took the
  reply.** It is then settled, with the text as its answer. When sending
  fails, the notification stays as it was, the words stay in the field, and
  a line says why.
- **One reply per notification.** A second one is refused, also from another
  device. While the first is still on its way the launcher says that. The
  one exception is a reply through the assistant: its approval then starts
  with "This email already has a reply." or "A reply to this email may
  already have been sent.", and it goes out when the person approves that
  (decision 2321). When that changed while the approval waited, nothing is sent and the
  assistant has to ask again.
- **It ends within two minutes,** also when the mail server falls silent.
- **When nobody knows whether a reply went out,** as the mail server stopped
  answering halfway, the notification stays open. It says on every device
  that a reply may already have been sent (decision 2313). The server keeps
  this in `notification_maybe_sent_reply_marks`, from before the mail is
  handed over, so it also holds when the server itself stops halfway.
- **The launcher always shows from which mailbox a reply is sent,** under
  the address it goes to (decision 2314).
- **A reply through the assistant answers the notification too**
  (decision 2320), so no second one goes out from the launcher unseen.
- **It goes out now or not at all.** Without a connection nothing is sent
  or kept to be sent later.
- **When the connection drops while it is sent,** the launcher says that it
  is not known whether it went out. The notification shows it when it did.
- The log says that a reply was sent or failed, never its text or address.

### The assistant's email tools

These tools belong to the email module. When a person presses Summarise,
Reply or Ask a question on an email card, the server hands that one email
to the assistant itself, also to an assistant without the module. Such an
assistant cannot open another email, and it cannot send a reply.

- **`email_read`** reads one kept email into the turn: the one named by
  its id, or the person's newest when no id is given. The newest is the
  newest by the email's own date, so an old email a search kept does not
  become the newest. It gives from, to, subject, date, text and the
  number of attachments.
- **`email_search`** searches the person's own mailboxes and the
  household's, so an assistant can answer questions about a person's
  email. It takes query words, and optionally a sender and a date range.
  It searches the kept emails first. Only when nothing is found there does
  it search the inbox at the mail provider, over IMAP. Every email it
  finds comes with its id, so `email_read` reads it whole and
  `email_reply` can answer it.
- **The search at the mail provider** looks in the inbox only, as the
  watch does. It brings back at most the five newest emails that match,
  each text cut at 8,000 characters in the result, and takes at most 30
  seconds per mailbox. It never changes a read flag and never moves the
  place the watch has reached. Query words in plain ASCII go as quoted
  IMAP strings. Words with other letters, such as é or ü, go in UTF-8:
  as literals with `CHARSET UTF-8`, and, when the server refuses that and
  offers `UTF8=ACCEPT`, again after enabling it. A server that refuses
  both gives the normal outcome "nothing found at the provider", not an
  error. A word with a control character is not sent at all, so the
  search is never made wider than asked. The date range goes as
  `SENTSINCE` and `SENTBEFORE`, by the date the email was sent, as the
  kept emails are searched.
- **Access is checked again when the result is put together.** For kept
  emails and emails from the provider alike, each mailbox's generation and
  owner are checked once more just before the result is given: a mailbox
  that was replaced, or no longer belongs to the person or the household,
  meanwhile gives nothing, even what it gave before another mailbox's
  search finished.
- **An email the search finds at the mail provider is kept,** for its
  mailbox's kept period, and is from then on a kept email like any other.
  The kept period counts from the moment it was found, not from the
  email's own date, so an older email is not removed at once.
  It is kept the same way as an email the watch notices: Reply-To,
  addresses, subject and the number of attachments alike. The search
  makes no notification, and it does not move the place the watch has
  reached. An email that is already kept is not kept twice. When the
  mailbox is replaced while the search runs, nothing is kept and that
  mailbox's emails are left out of the result.
- **When the watch later notices an email a search kept,** because it
  arrived after the watch's last look, it is not kept twice: it is a new
  email in the inbox and gets its normal notification then.
- **`email_reply`** replies to one kept email, named by its id, also one
  a search kept. The
  approval reads back the address, subject and text for that email, and
  the same email is used when the reply is sent, so an email that arrives
  while the approval waits cannot change where the reply goes. A reply
  goes to the email's Reply-To address when it has one, otherwise to its
  From address, and the approval shows that address.
- **A tool for a new email** (decision 2819) takes a person of the
  household, a subject and a text. Its approval reads them back with the
  address, always, also in a turn that is not marked.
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
- **It handles the emails one by one, never at the same time**
  (decision 1735). The others wait for their turn, in order, and their
  time limit starts when it comes. An email that needs no model does not
  wait for those that do. The model set is read when the turn comes, so
  after the admin clears or changes it no waiting email goes to the old
  one.
- The server part is built in New-email notifications: the stored
  setting, the admin messages to set, clear and read it, and its use for
  summaries and login codes. An admin sets it on the AI providers page,
  and the Email page shows it. See
  [the admin panel](../../visual/admin-panel.md).
- **A touch on the notification opens the email card's sheet** on the
  person's own devices. The sheet's last row, "Open in mail", uses the
  system's default mail opener, which can be an application or Gmail. A
  mail application that cannot open an exact message opens at its inbox.
  This is assumed until tested on devices.
- Reading: the desktop looks up the system's default handler for mail. An
  application is asked to open that exact message by its Message-ID,
  through a `mid:` link. When the handler is a browser, the message is
  opened in Gmail by a search on its Message-ID. When nothing can open
  it, one line says so.
- **A device that keeps to the least level** shows only "New email". The
  row has no buttons and opens no sheet.
- **An account is connected through IMAP in the first release.** The
  first release supports Gmail and other IMAP providers that accept an
  app password. Outlook.com is not one of them: Microsoft requires its
  own sign-in there, so Outlook.com is not supported in the first
  release. "Sign in with Google" for a mailbox is work of its own, tracked in
  [issue 943](https://github.com/ianwijma/virtual-assistant/issues/943)
  (decision 2568). "Sign in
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

- How does "Open in mail" on the desktop use the default mail opener
  (decision 2050)?
  Reading: the desktop looks up the system's default handler for mail. An
  application is asked to open that exact message by its Message-ID,
  through a `mid:` link; when the handler is a browser, the message is
  opened in Gmail by a search on its Message-ID. When nothing can open it,
  one line says so.
- From which mailbox does an assistant send a new email? A reply goes from
  the mailbox the email came to. (from decision 2819)
  Suggested answer: from the person's own mailbox. Without one it says so,
  and offers a notification in Heem instead.
- Which emails are "new or recent"? (from feedback 76)
  Reading: those of the past 24 hours, read or not.
