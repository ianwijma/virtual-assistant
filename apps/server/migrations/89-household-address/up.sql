-- The household's one address: a number address or a domain name, without a
-- scheme, port or path. Chosen in the first set-up. Null before that.
ALTER TABLE household_settings ADD COLUMN household_address TEXT;
