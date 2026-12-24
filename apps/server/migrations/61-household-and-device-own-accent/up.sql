-- Accent: the household and a device may have own colours too, each light and dark.
-- SQLite cannot widen a CHECK in place, so accent_name moves to a new column.
ALTER TABLE household_settings ADD COLUMN accent_name_with_own TEXT CHECK (accent_name_with_own IN ('tide', 'ember', 'aurora', 'moss', 'blossom', 'cherry', 'graphite', 'own'));
UPDATE household_settings SET accent_name_with_own = accent_name;
ALTER TABLE household_settings DROP COLUMN accent_name;
ALTER TABLE household_settings RENAME COLUMN accent_name_with_own TO accent_name;
ALTER TABLE household_settings ADD COLUMN accent_own_first_light_colour TEXT CHECK (accent_own_first_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE household_settings ADD COLUMN accent_own_first_dark_colour TEXT CHECK (accent_own_first_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE household_settings ADD COLUMN accent_own_second_light_colour TEXT CHECK (accent_own_second_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE household_settings ADD COLUMN accent_own_second_dark_colour TEXT CHECK (accent_own_second_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');

ALTER TABLE device_settings ADD COLUMN accent_name_with_own TEXT CHECK (accent_name_with_own IN ('tide', 'ember', 'aurora', 'moss', 'blossom', 'cherry', 'graphite', 'own'));
UPDATE device_settings SET accent_name_with_own = accent_name;
ALTER TABLE device_settings DROP COLUMN accent_name;
ALTER TABLE device_settings RENAME COLUMN accent_name_with_own TO accent_name;
ALTER TABLE device_settings ADD COLUMN accent_own_first_light_colour TEXT CHECK (accent_own_first_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE device_settings ADD COLUMN accent_own_first_dark_colour TEXT CHECK (accent_own_first_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE device_settings ADD COLUMN accent_own_second_light_colour TEXT CHECK (accent_own_second_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE device_settings ADD COLUMN accent_own_second_dark_colour TEXT CHECK (accent_own_second_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
