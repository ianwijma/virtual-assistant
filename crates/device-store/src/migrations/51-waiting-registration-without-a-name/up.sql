-- A household device gets its name and its room after an admin approved it (decision
-- 2829), so what waits is only the token. A request of before is not known at home any
-- more.
DELETE FROM waiting_household_registration;
ALTER TABLE waiting_household_registration DROP COLUMN device_name;
ALTER TABLE waiting_household_registration DROP COLUMN room_name;
