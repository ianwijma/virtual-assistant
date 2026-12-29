# The digest email

What a person missed, by email once an hour or once a day. Part of
[the server design](README.md).

Status: agreed.

## Design

- **Each person chooses it for themselves:** off, every hour, or every day at
  a time of theirs. It is off at first. An admin can set it for others, on
  the person's page, as every setting of a person.
- **Nothing new, no email.**
- **It is a timeline** (decision 2560): a line for each thing that happened,
  with its time, in the order it happened. It goes as a page and as plain
  text. The subject holds only counts, such as "2 lists changed, 1 new
  email".
- **It has no button** (decision 2563): the server is at home, so a link to
  it would work only there or over Tailscale.
- **The household's mail account sends it,** the one that sends the sign-in
  codes, to the address the person signs in with.

### What is in it

| Kind | What it tells (decisions 2561 and 2562) | What it never tells |
|---|---|---|
| Lists | A list that was shared, made, renamed or removed. What was added, ticked off, unticked, changed or removed, and by whom | Lists the person does not see now. What was in a list before it was shared with them |
| New emails, in the person's own mailboxes and the household's | Who it is from and the subject | The text. A subject that may hold a login code |
| Missed notifications | The title. For a reminder, what it is about | The text. What an approval is about: only that something waits |

- **A login code never leaves the house.** One check covers a subject, a
  sender, the title of a notification and the text of a reminder: words with
  both a digit, in any script, and a word for a code stay out. The server
  looks for a code only in a person's own mailbox, see [email](email.md). Of
  an email nobody looked at, as those of the household, a digit or a word for
  a code alone is enough. The line itself stays, as "a new email" or "a
  notification". "Dentist at 14:30" is told.
- **What the person did or has seen is left out.** A notification or an email
  that was seen, settled or deleted does not come. Who changes a list has
  seen what was changed in it before.
- **A digest that arrives in a watched mailbox is no news** for the next
  digest. It is known by its Message-ID.
- **At most 60 lines,** then a line that says how many more there are.

### When it comes

- **The hourly one comes at the whole hour, and not at night** (decision
  2564). The night is one setting for everyone, set by an admin on the
  Household page: 22:00 to 07:00 at first. The first digest after it holds
  everything.
- **The daily one comes at its own time,** whatever the hours. It is 08:00
  until the person chooses.
- All times are in the household's time zone.

### Nothing twice, nothing lost

- A digest is noted in `digest_sends` before the mail server gets it, and
  the note goes once the server took it. When sending fails it is tried
  again after 1, 2, 4 minutes and so on, up to an hour apart. The night and
  quiet hours hold back a later try too.
- **One that the mail server refused never holds up the next.** It certainly
  did not go out, so the next one covers its time as well. One that was
  refused for good is not tried again before that.
- **Its words are not kept.** Each try makes them again, with what the
  person may see and has not seen by then. The person is read again right
  before it: one who was removed or switched it off gets none.
- **A digest stops 30 seconds before the moment it is made,** so that a
  change that is just being written is told by the next one, and not lost.
- `digest_progress` holds up to when each person's digests went. The next
  one starts there, so a server that was off tells it later.
- **One case cannot be known:** the mail server took the email, and the
  answer got lost or the server stopped at that moment. Then it goes again,
  with the same Message-ID, by which a mail provider can tell. After a day
  of tries without an answer it counts as sent, so it holds up no later one.
- **Accepted as they are:** a person who is removed in the seconds before the
  mail server takes the email still gets it; a try whose answer got lost and
  that is refused later can tell some lines twice; a digest that takes over
  the time of a refused one is tried at once, so once an hour at most
  earlier than the wait; and a daily one, whose person chose the time, is
  tried again in the night too.

## Open questions

- "I think hourly should stop during the night. (Configurable) for
  everyone": who sets the night?
  Reading: an admin, once for the whole household. A person's own quiet
  hours hold the hourly digest back too.
- What does the digest say of a mailbox whose notifications show the least?
  Reading: only how many new emails there are, as its owner chose.
- What does the digest say of notifications forwarded from an application on
  a computer, such as a chat program?
  Reading: only how many there are and from which application, as those
  words stay in the house.
