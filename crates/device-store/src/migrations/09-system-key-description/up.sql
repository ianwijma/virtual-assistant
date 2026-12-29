-- The key the system (the GlobalShortcuts portal) reports for a push-to-talk
-- shortcut, as its own text. NULL when the app registers the key itself or the
-- system has not reported one. The suggested key stays the row's identity.
ALTER TABLE push_to_talk_shortcuts ADD COLUMN system_key_description TEXT;
