# Migrations

- One numbered folder per migration, with an `up.sql`: `02-name/up.sql`.
- A migration that is merged is never edited.
- A new thread adds the next number. Nothing else needs wiring.
- Each store of the core has a table of its own, with typed columns. There
  is no generic key-value table.
- `01-device-tables` makes the tables of the five stores: `outbox_changes`,
  `log_read_positions`, `saved_log_events`, `kept_sign_in` and `last_page`.
- A log id is stored as text: `household` or `person:<id>`, as on the server.
- Names in the schema say what they hold. Vague words such as `thing` or `data` on their own are not used (see "Names" in `AGENTS.md`).
