# Feedback

Reporting a bug or suggesting a feature from inside any app. Part of
[the server design](README.md).

Status: draft. This is among the first features to be built. It is a
feature of the system; a [module](../modules/README.md) gives assistants
the tools to use it.

## Why it exists

Reports become issues in a private GitHub repository of their own
(decision 2476),
[ianwijma/virtual-assistant-feedback](https://github.com/ianwijma/virtual-assistant-feedback),
apart from the code. This collects
feedback quickly, and agents can be pointed at the issues to fix bugs and
add features. It is the main way the project iterates after the first
release.

## Design

- Every app has "Report a bug" and "Suggest a feature".
- **Anyone may file one:** any member, from an app or by voice, and also
  an unrecognised voice through a guest assistant. Everything waits for
  an admin's review.
- **A report waits for an admin first.** It is kept on the household
  server and nothing leaves the house yet.
- **An admin is notified** that a report or a suggestion has arrived. It
  is an item in [Notifications](notifications-and-routing.md) of every
  admin, routed like any household notification. Two things differ: when
  no rule matches, it goes not only to the admin's phone and open personal
  web apps but also to the admin's own desktops, as the preview opens there.
  It never reaches a household device, also when a rule names one.
- **An admin reviews it** from the report's own notification on the
  desktop, which opens a preview of the GitHub issue exactly as it will
  be created. The report leaves the house, and logs can contain email
  subjects or clipboard text. The preview is drawn in
  [components](../../visual/components.md#feedback-preview). The
  [admin panel](../clients/web-admin.md) can use the same card later, in
  its own package.
- **On a phone a report is reviewed in the admin panel.** A touch on its
  notification, in the phone's own list or in the app, opens the browser
  with the panel at that report, signed in with the
  [quick link](../clients/web-admin.md#the-admin-backend). The link leads
  to the household's own server.
- **A touch also works after Android ended the app.** The notification in
  the phone's list holds only its id. The app starts, connects, and asks the
  server which report it is about, with `feedback.find_report`. The server
  answers only an admin. When home cannot be reached within a minute, Heem
  is open and no browser opens.
- **When the report was dealt with meanwhile, the panel says only that.** It
  shows no other report in its place.
- **The table `notification_feedback_reports` says which report a
  notification is about,** with exactly the columns `notification_id` and
  `report_key`. A row is deleted when either the notification or the
  report is.
- **The admin can remove attached facts, single log lines or all logs**
  before the issue is created, in case they hold sensitive information.
  The issue is created from what is left. The person who files a report
  sees no preview of the issue. They see only the lines of the chat that go
  along.
- **The admin can change the title and the words on the Feedback page,** in
  two fields that are always open (decision 2474). The issue gets the
  edit. What the person wrote is kept beside it, on the server only. The
  preview on the desktop shows the edit, and does not change it.
- **The table `feedback_report_text_edits`** holds one row for each report
  that was edited, with exactly the columns `report_key`, `edited_title`,
  `edited_words`, `edited_by_person_key` and `edited_at`. A later edit
  takes the place of the earlier one.
- **The admin creates the issue,** and it is filed under their own GitHub
  account. Each admin enters their own GitHub token for this. An
  admin without a token can read reports but cannot send them on. No app
  carries a GitHub credential.
- Duplicate reports are not detected. They are sorted out on GitHub.
- **Making a report asks no approval of the person who makes it,** also when
  the chat has read something from outside. It does not count as sending a
  message: it stays at home until an admin has reviewed it (decision 2823).
- **An admin can reject a report** (decision 2813). It leaves the list and
  can be brought back for 30 days. Then it is deleted with its pictures.
- **A report made in a chat takes the last 10 lines of that chat along**
  (decision 2814). The assistant says so. The person and the admin can each
  take lines out before it is sent.
- **A report can name the day it is about** (decision 2815), and each log
  line has a time. Log lines are not kept on disk for this yet; that comes
  later.
- **A person can add to a report they sent** (decision 2816). An admin
  reviews the addition like a report. When the report is already an issue,
  the addition becomes a comment on that issue.
- **The Feedback page has one line for the admin's own token,** at the
  top: whether there is one, whether it works and the GitHub account it
  belongs to. Its button opens a sheet with the steps and the field
  (decision 2216).
- **Without a token the preview on the desktop has the button "Add your
  token",** in the place of Create issue. It opens the Feedback page of
  the admin panel, signed in. The preview stays open, and is read again
  when the admin comes back to it.
- **The admin panel explains how** to make a token, in that sheet. It is a
  token for only the feedback repository, with two rights: to write
  issues, and to write contents for the pictures. GitHub gives such a
  token only to the owner of the repository. Someone the owner invited
  needs a classic token with the right `repo`, which opens all their
  repositories. The sheet says so.
- **A token is checked before it is stored.** The server asks GitHub
  whose it is, what it may do, and whether it opens the feedback
  repository. A token GitHub does not take, one that may not create
  issues, and one that cannot open that repository are refused, and the
  earlier one stays. When
  GitHub cannot be reached the token is stored, and the page says it was
  not checked. For a token of chosen repositories GitHub does not say what
  it may do, and the page says so.
- **The token goes in and never comes out.** It is in the
  [vault](vault.md), and no reply, log or browser storage holds it. An
  admin reads the state of, uses and removes only their own.
- **An admin who is removed or becomes a member loses their token:** it is
  deleted from the vault, and a restore does not bring it back. It is a key
  to their own GitHub account, and nobody else could remove it.
- **Without a token the admin gets a link** to GitHub's page for a new
  issue, with the report filled in. It holds what is left of the report. A
  report too long for a link of 4,500 characters is cut: the oldest log
  lines first, then the end of the person's words, and the issue says so.
  GitHub loses a longer link when the admin still has to sign in.
- **That link is made at the press,** from the report as the server holds
  it then, as it carries the report's words. When the report is not what
  the page shows, GitHub is not opened and the page shows how it is now.
- **An admin can mark a report as reported,** as the server cannot see
  that an issue was created by hand (decision 2218). The panel asks first.
  The report then counts as sent, without the address of an issue. This
  also clears a report whose send ended without an answer from GitHub.
- **After a send the report stays on the Feedback page.** Its button says
  "Sent to GitHub", and beside it stands "Issue created. Open issue"
  (decision 2473). One marked by hand says "Marked as reported." there.
  It cannot be changed any more, and is gone when the page is opened
  again.
- **The Feedback page follows the server.** A report that comes in shows at
  once, and one that another admin sent goes. The report that is open
  stays open, with what was typed in it. The server tells the devices of
  the admins only that the list changed, not what is in it.
- **The issue names who filed it,** in a chip, "From Sam", in the issue and
  in its preview. Until the server stores a person's name (decision 519),
  the chip says "From a member" or "From a guest", so no part of an email
  address reaches a public issue.
- **Attached automatically:** app version, platform, device type and recent
  logs. The app that files the report sends its version, platform, device
  type and its own recent log lines with the report, and the server adds
  its own version and its own recent log lines.
- **A report made by talking to an assistant has the same.** The server asks
  the app on the device the person talks to for its version, platform and
  log lines, and waits 3 seconds at most. Without an answer the report is
  kept without them.
- **An app always has a few lines to send:** it notes its version when it
  starts, and each time it connects to home or loses the connection.
- **The admin panel files reports too** (decision 2475). "Report a bug or
  idea" at the foot of the side bar, above "Sign out", is there on every
  page, for a member too. It opens a sheet with the choice between a bug
  and a suggestion, and the same form as the apps. It sends the errors and
  warnings of the page and the name of the browser as its log lines: only
  the messages, never an object.
- **A person can add up to 4 pictures** to a report, in the apps and in the
  admin panel (decision 2471). The page makes each smaller first, so that a
  report also goes out over a phone's connection. The form says that an
  admin can send them to GitHub. A report made by talking has none.
- **The server makes every picture anew,** from what is seen in it. The
  place, the device and the time that a photo can carry are gone before it
  is stored. What see-through parts hide becomes white. It takes JPEG and
  PNG, 4 pictures of 500,000 bytes each, that unpack to at most 32 MB, and
  keeps a JPEG of at most 2,000 pixels a side. It unpacks one picture at a
  time. A report with a picture it cannot read is refused.
- **Pictures get time by their size, both ways:** the app and the server
  count on a line of at least 16 KB a second, so a slow line does not break
  the connection. The extra time ends as soon as the other side has them.
- **The admin sees every picture whole** and can remove each one, on the
  Feedback page and in the preview on the desktop. The report cannot be
  sent until every picture is drawn. The page says that the pictures go
  into the repository, only while it is private, and stay in its history.
- **The pictures go to the branch `attachments`** of the feedback
  repository, in a folder with the number of the issue (decisions 2472 and
  2478). The issue is made first, then the pictures are stored as one
  commit, and then the issue shows them. A repository without any commit
  gets a README first, that says what it is for: GitHub takes no files for a
  branch before that. A removed picture never leaves the
  server. The link for an admin without a token takes no pictures along.
- **Pictures go only to a private repository.** The server asks GitHub each
  time, just before they go. The owner of the repository and everyone they
  invited to it can see them. When GitHub does not say that it is private,
  the issue is made without them and the page says why.
- **When the pictures cannot be added the issue stays,** and says that the
  Heem server still has them. The report stays on the Feedback page with the
  reason, "Try the pictures again" for the same issue, and "Leave them out".
  A server that stopped while it added them counts as failed when it starts
  again. A new try changes only the line about the pictures in the issue.
- **The table `feedback_picture_uploads`** says how that went, one row for
  each report sent with pictures, with exactly the columns `report_key`,
  `upload_state` (`running`, `added`, `failed` or `left_out`),
  `failure_text` and `changed_at`.
- **Picture files without a report are deleted** when the server starts. A
  server that stops while it stores a report can leave them.
- **The table `feedback_report_pictures`** holds one row for each picture,
  with exactly the columns `report_key`, `picture_position`,
  `picture_file_name`, `width_pixels`, `height_pixels`,
  `removed_by_person_key` and `removed_at`. The files are in the folder
  `feedback-pictures` of the data folder.
- **The table `waiting_feedback_report_pictures` on the device** holds the
  pictures of a report that waits for home, with exactly the columns
  `device_report_key`, `picture_position` and `picture_base64`. They are
  deleted with the report.
- **The title of a report filed from an app** is the first line of the
  person's words, cut to 80 characters. The person types no separate
  title (decision 1960).
- **The app sends at most its last 200 log lines.** The server adds its
  own last 100, kept in memory and forgotten on restart. Each line is
  marked `[app]` or `[server]` (decision 1961).
- **The server takes keys out of every log line,** of an app, of the admin
  panel and its own, before it keeps the line (decision 2477). A password,
  a token or a key becomes "[removed]", and an address loses what comes
  after the `?`. This is by what such things look like, so it can miss
  one. The admin still reviews every line in the preview and removes what
  should not go out.
- **The server cuts what an app sends,** so a full report fits in one
  GitHub issue (limit 65,536 characters): the person's words to 4,000
  characters, each log line to 180 characters, and the version, platform
  and device type to 100 characters each. A cut report is still filed
  (decision 1963).
- **The package "Report a bug from the apps" of stage 5 builds the app's
  part** (decision 1616): a device message that files a report with the
  app's version, platform, device type and recent log lines, and the
  screen in the settings of the desktop and phone apps, drawn first.
- **Where it sits:** the settings of the desktop and phone apps have a
  group "Feedback", before "About", with the rows "Report a bug"
  ("Something does not work") and "Suggest a feature" ("Something you
  would like"). Each row opens its own page, like the other pages of the
  settings (decision 2140).
- **The search of the settings finds both rows,** on their title and
  description (decision 2150).
- **The page** has one field for the person's words, the line "Sends the
  app version, platform, device type and recent logs. An admin looks at
  it before it leaves home." and Send. The field says "What went wrong?"
  for a bug and "What would you like?" for a suggestion (decision 2147).
- **A title that does not fit in the middle of a phone's top bar** moves
  into the empty space at its right, such as "Suggest a feature"
  (decision 2147).
- **Typed words stay while the settings are open** when a person goes back
  without sending, and nothing is asked. Leaving the settings clears them
  (decision 2149).
- **When home has confirmed the report the page closes,** and a line in
  the settings says "Bug report sent. An admin looks at it first."
  (decision 2141) or "Suggestion sent. An admin looks at it first."
  (decision 2147). It stays until the person opens another page or leaves
  the settings (decision 2151).
- **When home refuses a report** the page stays open with the words, and
  says "The report was not sent. Try again." or "The suggestion was not
  sent. Try again." (decision 2148). The report stays on the device until
  home has it. It is tried again on the next connection, or when the person
  presses Send again: the same words are the same report, which home keeps
  once, and changed words replace it. Until then its row says "Waiting to
  send" and it counts.
- **When home cannot be reached the page works as usual.** After Send the
  page closes, the row says "Waiting to send", and the report goes out
  when home is back (decision 2142). It counts in the top bar like every
  change that waits, see
  [saving a change](settings.md#saving-a-change). Once it has gone out
  only the "Waiting to send" goes; no line shows (decision 2151). When
  home refuses a report that waited, it keeps waiting and is tried again
  on the next connection (decision 2152).
- **The table `waiting_feedback_reports` on the device** holds one row for
  each report that waits, with exactly the columns `device_report_key`,
  `report_kind`, `words`, `app_version`, `device_form` and
  `written_at_ms`. The form is one of the rows of `device_form_names`: a
  phone, a tablet, a desktop, a web app or an admin panel. A report that
  cannot be kept is never dropped in silence: the page says that it was not
  sent, and keeps the words. A row is deleted once home has the report, and at a
  sign out or a reset (decision 2145). When a person changes a refused
  report and sends it again, the new row takes the place of the old one.
- **The app keeps its last 200 log lines in memory only,** forgotten when
  the app restarts. After a crash the lines from before it are gone
  (decision 2143). The one exception is a report that waits for home: its
  lines are stored with it, in the table
  `waiting_feedback_report_log_lines` with exactly the columns
  `device_report_key`, `line_position` and `log_line`, and are deleted
  with it (decision 2146).
- **Trimming the preview is saved with the save bar.** An admin removes
  facts or log lines from the preview, and the trim is kept with the save
  bar before the report is sent.
- A report waits on the server until an admin sends it, and until there
  is internet.
- **The repository is a setting.** Its default is the project's feedback
  repository. An admin can change it, but this is discouraged: reports
  help most when they all arrive in one place. The setting sits with the
  advanced settings and shows a warning before it is changed.
- **The feedback reports' admin messages** (list, preview, send) are
  built by the "Admin backend" work package, since the admin features
  page needs them and the Feedback package added none (decision 1209).
  It also builds `feedback.remove_attachment` and `feedback.remove_logs`,
  and their undo, since the service has them.

## What exists to draw on

The earlier voice assistant has a working version, by voice only:

- the report is kept as a draft first;
- secrets are scrubbed, and the conversation is never included;
- the owner reviews it in the admin page and presses Send;
- it is sent exactly once, with a token the admin stored;
- without a token, the admin gets a prefilled "new issue" link.

Its repository name is hard-coded. Here it is a setting with a default.

## Open questions

- The feedback repository is private now, so only its owner and people they
  let in can create issues there. A token with `public_repo` cannot. The
  owner thinks of a relay server that creates the issues, so that a
  household needs no GitHub token. Does it come, where does it run, and
  how does it keep out spam?
- How does a person take a line of the chat out of their report? (from
  decision 2814)
  Reading: a card shows the lines that go along, and each can be taken out
  until an admin sends the report. On a device without a screen they say
  so, and then no line goes along.
- Does the review by an admin go too, now that nobody is asked to approve
  their own report? (from feedback 73 and 74)
  Reading: no. Only the question to the person who makes the report goes.
  An admin still reviews it before it leaves the house.

Two more readings are listed under "To confirm": how the pictures get into the
repository, and the server's version in a report.
