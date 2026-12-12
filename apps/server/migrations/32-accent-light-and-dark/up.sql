-- Accent: a person's own colours, each light and dark.
ALTER TABLE person_settings ADD COLUMN accent_own_first_light_colour TEXT CHECK (accent_own_first_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE person_settings ADD COLUMN accent_own_first_dark_colour TEXT CHECK (accent_own_first_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE person_settings ADD COLUMN accent_own_second_light_colour TEXT CHECK (accent_own_second_light_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');
ALTER TABLE person_settings ADD COLUMN accent_own_second_dark_colour TEXT CHECK (accent_own_second_dark_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]');

UPDATE person_settings SET
    accent_own_first_light_colour = accent_own_first_colour,
    accent_own_first_dark_colour = accent_own_first_colour,
    accent_own_second_light_colour = accent_own_second_colour,
    accent_own_second_dark_colour = accent_own_second_colour;

ALTER TABLE person_settings DROP COLUMN accent_own_first_colour;
ALTER TABLE person_settings DROP COLUMN accent_own_second_colour;
