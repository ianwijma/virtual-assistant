-- The household's one address: a number address or a domain name, without a
-- scheme, port or path. Chosen in the first set-up. Null before that.
ALTER TABLE household_settings ADD COLUMN household_address TEXT;

-- When the set-up's AI provider step fixed the household's address. It stays
-- fixed when that step's assistant is deleted later. Null before the step. A
-- household that was never named gets its row then, under the name "Heem".
ALTER TABLE household ADD COLUMN household_address_fixed_at_ms INTEGER;
