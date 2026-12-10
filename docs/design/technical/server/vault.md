# Vault

The one place on the server where the system's secrets are kept. Part of
[the server design](README.md).

Status: draft. Only the outline is decided.

## Design

- The vault is a system feature. Every part of the system that needs a
  secret keeps it here, and nowhere else.
- What it holds:
  - the keys and sign-ins of the [AI providers](ai-providers.md) and the
    cloud speech providers;
  - the mail account the server sends sign-in codes from;
  - each admin's GitHub token, for [feedback](feedback.md);
  - people's [email](email.md) credentials.
- The server uses these when it needs them.
- **A sign-in that a vendor's command-line tool keeps is separate.** The
  tool keeps its credential in its own file, which is not the file where
  the server keeps its secrets. See [AI providers](ai-providers.md).
- **Data on disk is protected by the operating system's disk
  encryption.** The server does not encrypt its data itself. Hardware
  that is sold ships with disk encryption switched on.
- **In the first release the secrets are kept unencrypted.** The API keys
  and sign-ins sit in a plain file that only the server's user can read,
  like an environment file, and the server relies on the operating
  system's disk encryption. A key tied to the machine would be lost when
  the machine dies, and anyone with access to the server has access to
  everything else anyway. The file sits in the server's data folder, see
  [the server](README.md#where-it-keeps-its-files).
- **An AI provider's API key reaches the vault in the first set-up.**
  `setup.ai_provider` carries the key, and the server stores it in the
  vault. This is built in M1, the joined path.
- **The admin panel lists the names of the stored secrets, and can set,
  replace or remove a secret.** It never shows a stored secret back: the
  server sends no secret to the panel (decision 1203).
- **Encrypting the secrets comes later,** together with the vault for
  sealed data and the password manager. The vault is built so that
  encryption can be added without a painful migration.

## Not in the first release

These were considered and are put off until after the first release:

- **Sealed data:** data that only a person's own devices can read, with
  keys the server never holds, a recovery sheet and a recovery copy.
- **A password manager,** with shared passwords.

They belong together, because a password manager should not be built
without sealed data.

## Open questions

- Sealed data and a password manager, after the first release: data
  only a person's own devices can read, with a recovery sheet and a
  recovery copy. The earlier answers on this are decisions 122 to 139.
- Where does the vault sit in the admin panel and how is it laid out?
  Built for now: "Vault" is a side-bar destination after Speech, with a
  key icon, and has no list column. Its page lists the stored names,
  each with "Replace" and "Remove", and "Add a secret" below.
  Suggested answer: as built.
- Does removing a secret ask first?
  Built for now: a sheet "Remove <name>?" with "Anything that uses this
  secret stops working until it is set again." and Cancel / Remove.
  Suggested answer: as built.
- How is a secret's name shown?
  Built for now: as stored, for example `openrouter_api_key`.
  Suggested answer: as stored for now; friendly labels for known names
  can come later.
- What happens when "Add a secret" is given a name that is already
  stored?
  Built for now: the value is replaced without a warning, as `vault.set`
  does.
  Suggested answer: as built.
