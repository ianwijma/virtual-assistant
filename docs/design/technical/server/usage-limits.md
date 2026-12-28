# Usage limits

How much of each outside service is used, and telling the admins before a
limit is reached. Part of [the server design](README.md).

Status: agreed.

## Design

- **Only what a service tells is shown, never a guess.** A service that
  tells less shows less.
- **The admin panel has a page "Usage"** with a bar for every limit, how
  much is used and when it starts again (decision 2556). How it looks is in
  [the admin panel](../../visual/admin-panel.md). Only admins see it.
- **Only services that are set up are on it:** a key in the vault, or a
  tool with someone signed in.

| Service | What it tells | How it is asked |
|---|---|---|
| Claude Code | Percent used of each window, and when it starts again | The request `get_usage` to the tool. Its makers call it experimental |
| Codex | Percent used of each window, and when it starts again | `account/rateLimits/read` to its app-server |
| OpenRouter | Used of the limit of the key, when the key has one, and how often it starts again: its documentation says when, at midnight UTC, on Monday or on the first of the month | `GET /api/v1/key` |
| ElevenLabs | Characters used of the limit, and when it starts again | `GET /v1/user/subscription` |
| Cartesia | Only the credits left, and only to an admin key | `GET /balance` |
| Deepgram | Only the money left, to a key with the role Admin or Owner | `GET /v1/projects/{id}/balances` |

- **Asking costs nothing.** No question goes to a model or a voice.
- **The services are asked in the background,** every half hour, and when an
  admin opens the page and the answers are older than 5 minutes.
- **Claude Code and Codex are asked in a process of their own,** which ends
  after the answer. A running conversation is not touched.
- **When a service cannot be asked for a while,** what it told before stays,
  with its time. A limit that started again since then is left out, as
  nothing is known of the new one.
- **What the services tell is kept in memory and forgotten on restart.** It
  is asked again a minute after the start.

## Warnings

- **Every admin gets a notification of their own,** never a household
  device: when a limit is near, and when it is reached. It goes by their
  routing and quiet hours, from the source "usage limits".
- **An admin sets from which percentage a limit is near** (decision 2557).
  It is 80 at first. Empty: only a limit that is reached tells.
- **Deepgram and Cartesia have no percentage.** For each of them an admin
  sets an amount to warn below (decision 2558). Empty: only when nothing is
  left.
- **Each warning comes once until the limit starts again,** also after a
  restart. The table `usage_limit_notices` holds what was told, written in
  the same save as the notifications: every admin is told and it is noted,
  or neither, and the next ask tries again. A limit that is 5 points or
  more below the warning counts as new too.
- **An admin who raises the percentage may get a warning again** for a limit
  that was told already, as it is then well below the new one.
- **The admin key of Cartesia is optional** (decision 2559). It is in the
  vault as `cartesia_admin_key` and only reads the balance. Without it the
  page says that Cartesia does not tell.

## Verified and assumed

- Verified on 28 December 2026 with the pinned versions of Claude Code
  (2.1.348) and Codex (0.174.0), in an empty folder without a sign-in: both
  requests are answered, and no message goes to a model.
- From the documentation of the services, never tried with a real account:
  the answers with real numbers in them.

## Open questions

- "Configurable I think": what of the warnings is set by an admin?
  Reading: the percentage. A limit that is reached always tells.
