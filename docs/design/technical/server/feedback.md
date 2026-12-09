# Feedback

Reporting a bug or suggesting a feature from inside any app. Part of
[the server design](README.md).

Status: draft. This is among the first features to be built. It is a
feature of the system; a [module](../modules/README.md) gives assistants
the tools to use it.

## Why it exists

Reports become issues in a public GitHub repository of their own,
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
- **A report goes to the admin panel first.** It is kept on the household
  server and nothing leaves the house yet.
- **An admin is notified** that a report or a suggestion has arrived. It
  is an item in [Notifications](notifications-and-routing.md) of every
  admin, routed like any household notification.
- **An admin reviews it** in the
  [admin panel](../clients/web-admin.md), and sees a preview of the
  GitHub issue exactly as it will be created. The repository is public,
  and logs can contain email subjects or clipboard text. The preview is
  drawn in [components](../../visual/components.md#feedback-preview).
- **The admin can remove attached facts, single log lines or all logs**
  before the issue is created, in case they hold sensitive information.
  The issue is created from what is left. The person's own words cannot be
  changed in the preview. The person who files a report sees no preview.
- **The admin creates the issue,** and it is filed under their own GitHub
  account. Each admin enters their own GitHub token for this. An
  admin without a token can read reports but cannot send them on. No app
  carries a GitHub credential.
- Duplicate reports are not detected. They are sorted out on GitHub.
- **The admin panel explains how** to make a GitHub account and a token.
- Attached automatically: app version, platform, device type and recent
  logs.
- A report waits on the server until an admin sends it, and until there
  is internet.
- **The repository is a setting.** Its default is the project's feedback
  repository. An admin can change it, but this is discouraged: reports
  help most when they all arrive in one place. The setting sits with the
  advanced settings and shows a warning before it is changed.

## What exists to draw on

The earlier voice assistant has a working version, by voice only:

- the report is kept as a draft first;
- secrets are scrubbed, and the conversation is never included;
- the owner reviews it in the admin page and presses Send;
- it is sent exactly once, with a token the admin stored;
- without a token, the admin gets a prefilled "new issue" link.

Its repository name is hard-coded. Here it is a setting with a default.

## Open questions

- Reading: "discouraged" means the setting for the feedback repository
  sits with the advanced settings and shows a warning before it is
  changed.
- The drawn feedback preview names the person who filed a report in a
  chip, "From Sam", and the issue is public. The server's `Person` has
  no name yet, so the Feedback package shows the part of the email
  address before the @, or "Guest". What does the chip show until a
  person's name is stored?
  Suggested answer: the chip shows the person's name as drawn. Until the
  server stores a name (decision 519), it shows "From a member" or "From
  a guest", so no part of an email address reaches a public issue.
- Which part supplies what is attached to a report automatically: app
  version, platform, device type and recent logs? The Feedback package
  has only the seam for it, with a test fake.
  Suggested answer: the app that files the report sends its version,
  platform, device type and its own recent log lines with the report, and
  the server adds its own recent log lines. Each client package builds
  its part when it adds its "Report a bug" screen.
