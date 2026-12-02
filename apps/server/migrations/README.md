# Migrations

- One numbered folder per migration, with an `up.sql`: `02-name/up.sql`.
- A migration that is merged is never edited.
- A new thread adds the next number. Nothing else needs wiring.
- Names in the schema say what they hold. Vague words such as `thing` or `data` on their own are not used (see "Names" in `AGENTS.md`).
