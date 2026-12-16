-- Email: the mailboxes the server watches, and the emails it keeps: the new
-- ones it noticed, and the ones a search found at the mail provider.
-- The app password is not here. It is in the vault.

CREATE TABLE email_mailboxes (
    -- The mailbox's opaque id, made by the server.
    mailbox_id TEXT PRIMARY KEY,
    -- The person the mailbox belongs to. Null: the household's mailbox.
    owner_person_id TEXT REFERENCES people (person_id) ON DELETE CASCADE,
    -- The mailbox's email address. Replies are sent from it.
    email_address TEXT NOT NULL,
    -- The server that is read.
    imap_host TEXT NOT NULL,
    imap_port INTEGER NOT NULL,
    imap_security TEXT NOT NULL CHECK (imap_security IN ('tls')),
    -- The server that sends replies.
    smtp_host TEXT NOT NULL,
    smtp_port INTEGER NOT NULL,
    smtp_security TEXT NOT NULL CHECK (smtp_security IN ('tls', 'starttls')),
    -- The name to sign in with, on both servers.
    login_name TEXT NOT NULL,
    -- How much of a new email its notification shows.
    notification_level TEXT NOT NULL DEFAULT 'title'
        CHECK (notification_level IN ('least', 'title', 'summary')),
    -- How many days an email is kept.
    kept_for_days INTEGER NOT NULL DEFAULT 7,
    -- The highest email number seen in the inbox. Null before the first check.
    last_seen_uid INTEGER,
    -- The inbox's number series. When it changes, the numbers start again.
    uid_validity INTEGER,
    -- When it was added, in milliseconds since 1970.
    created_at INTEGER NOT NULL,
    -- Goes up by one when the mailbox is replaced by another account or owner.
    -- The app password is in the vault under a name that holds it, and the
    -- watch writes only while the number is the one it read.
    generation INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX email_mailboxes_owner ON email_mailboxes (owner_person_id);

CREATE TABLE emails (
    -- The email's opaque id, made by the server.
    email_id TEXT PRIMARY KEY,
    mailbox_id TEXT NOT NULL REFERENCES email_mailboxes (mailbox_id) ON DELETE CASCADE,
    -- The email's number in the inbox.
    imap_uid INTEGER NOT NULL,
    -- The inbox's number series when it was noticed. A new series starts the
    -- numbers again, so a number alone does not say which email it is.
    uid_validity INTEGER NOT NULL,
    -- The Message-ID header. Replies point to it.
    message_id_header TEXT,
    from_address TEXT NOT NULL,
    -- Who it is from, as a person would read it: the name, else the address.
    from_display TEXT NOT NULL,
    -- Where a reply goes: the Reply-To address, else the From address.
    reply_address TEXT NOT NULL,
    -- The addresses it was sent to, joined with commas.
    to_addresses TEXT NOT NULL,
    subject TEXT NOT NULL,
    -- When it was sent, in milliseconds since 1970. Null when it has no date.
    sent_at INTEGER,
    -- Only the plain text is kept.
    body_text TEXT NOT NULL,
    -- 0: the text could not be fetched, and `body_text` says so. A later
    -- fetch that has the text puts it in, under the same email id.
    body_text_complete INTEGER NOT NULL DEFAULT 1 CHECK (body_text_complete IN (0, 1)),
    attachment_count INTEGER NOT NULL,
    -- When the server noticed it, or a search found it, in milliseconds since
    -- 1970. The kept period counts from here.
    received_at INTEGER NOT NULL,
    -- The id of the notification for it, made when the watch keeps the email.
    -- Posting it again with this id changes nothing. Null: a search found the
    -- email at the mail provider, and it is never notified.
    notification_id TEXT,
    -- When that notification was saved, in milliseconds since 1970. Null until
    -- it is: the watch posts it again on its next look.
    notified_at INTEGER,
    UNIQUE (mailbox_id, uid_validity, imap_uid)
);

CREATE INDEX emails_received_at ON emails (received_at);
CREATE INDEX emails_notification ON emails (notification_id);

-- New emails whose text the mail server did not give, for a while: a time
-- limit or an error. The watch does not keep such an email and tries it again
-- at its next look, up to a limit; then it keeps it without its text.
CREATE TABLE email_text_fetch_failures (
    mailbox_id TEXT NOT NULL REFERENCES email_mailboxes (mailbox_id) ON DELETE CASCADE,
    uid_validity INTEGER NOT NULL,
    imap_uid INTEGER NOT NULL,
    -- How many looks could not fetch the text.
    failed_tries INTEGER NOT NULL,
    PRIMARY KEY (mailbox_id, uid_validity, imap_uid)
);

-- The notifications of deleted emails that are still to be removed from the
-- devices. Written in the transaction that deletes the emails, so a restart
-- cannot leave one behind; the row goes once the removal is done.
CREATE TABLE email_notification_removals (
    notification_id TEXT PRIMARY KEY
);

-- The tool results in a conversation that hold an email. A conversation that
-- holds one is marked: it asks before it sends a message, spends money or
-- touches security.
CREATE TABLE email_reads_in_conversations (
    conversation_id TEXT NOT NULL,
    -- The entry that holds the email's text.
    entry_number INTEGER NOT NULL,
    -- The email that was read. Null when it is not known. No foreign key: the
    -- email may be deleted while the mark stays.
    email_id TEXT,
    -- When it was read, in milliseconds since 1970.
    read_at INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, entry_number),
    FOREIGN KEY (conversation_id, entry_number)
        REFERENCES conversation_entries (conversation_id, entry_number) ON DELETE CASCADE
);
