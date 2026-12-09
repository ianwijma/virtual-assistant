-- Settings in typed tables: one table per scope, a column for every designed setting.
-- Every column may be empty: empty means not set at that scope. A switch is 0 or 1.
-- The record versions of the event log keep the versions; the audit log
-- (setting_changes) stays as it is.

DROP TABLE setting_values;

-- The household's own values. One row, like the household table.
CREATE TABLE household_settings (
    household_id INTEGER PRIMARY KEY CHECK (household_id = 1),
    -- Accent: one of the seven built-in names. Only a person has an own accent.
    accent_name TEXT CHECK (accent_name IN ('tide', 'ember', 'aurora', 'moss', 'blossom', 'cherry', 'graphite')),
    -- Screens and conversations.
    card_large_seconds INTEGER CHECK (card_large_seconds >= 0),
    idle_figure_changes INTEGER CHECK (idle_figure_changes IN (0, 1)),
    conversation_close_seconds INTEGER CHECK (conversation_close_seconds >= 0),
    conversation_memory_seconds INTEGER CHECK (conversation_memory_seconds BETWEEN 0 AND 3600),
    archive_old_conversations INTEGER CHECK (archive_old_conversations IN (0, 1)),
    archive_after_days INTEGER CHECK (archive_after_days >= 0),
    delete_archived_after_days INTEGER CHECK (delete_archived_after_days >= 0),
    -- Guests and browsers.
    guests_allowed INTEGER CHECK (guests_allowed IN (0, 1)),
    any_browser_reaches_guest_assistant INTEGER CHECK (any_browser_reaches_guest_assistant IN (0, 1)),
    -- Wallpapers and the glance bar.
    wallpaper_gallery_id TEXT,
    pinned_glance_bar_kind TEXT CHECK (pinned_glance_bar_kind IN ('alarms', 'urgent_items', 'list')),
    pinned_glance_bar_list_id TEXT,
    -- Voice.
    keep_wrong_match_snippets INTEGER CHECK (keep_wrong_match_snippets IN (0, 1)),
    wake_word_threshold REAL CHECK (wake_word_threshold BETWEEN 0 AND 1),
    interruption_pause_after_ms INTEGER CHECK (interruption_pause_after_ms >= 0),
    interruption_silence_reset_ms INTEGER CHECK (interruption_silence_reset_ms >= 0),
    interruption_resume_after_ms INTEGER CHECK (interruption_resume_after_ms >= 0),
    -- Time, language, notifications and feedback. An IANA name; empty or unknown is UTC.
    household_time_zone TEXT,
    interface_language TEXT,
    settled_notifications_kept_days INTEGER CHECK (settled_notifications_kept_days >= 0),
    feedback_repository TEXT
);

-- A person's own values.
CREATE TABLE person_settings (
    person_id TEXT PRIMARY KEY REFERENCES people (person_id) ON DELETE CASCADE,
    -- Accent: a built-in name, or `own` with two colours.
    accent_name TEXT CHECK (accent_name IN ('tide', 'ember', 'aurora', 'moss', 'blossom', 'cherry', 'graphite', 'own')),
    accent_own_first_colour TEXT CHECK (accent_own_first_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'),
    accent_own_second_colour TEXT CHECK (accent_own_second_colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'),
    -- Conversations and approvals. An empty or 0 reminder is off.
    conversation_memory_seconds INTEGER CHECK (conversation_memory_seconds BETWEEN 0 AND 3600),
    approval_reminder_after_answers INTEGER CHECK (approval_reminder_after_answers >= 0),
    approval_reminder_after_silence_seconds INTEGER CHECK (approval_reminder_after_silence_seconds >= 0),
    -- Notifications and chat. The morning time is a minute of the day.
    notification_main_action TEXT CHECK (notification_main_action IN ('open', 'acknowledge')),
    morning_minute INTEGER CHECK (morning_minute BETWEEN 0 AND 1439),
    chat_history_advanced_mode INTEGER CHECK (chat_history_advanced_mode IN (0, 1))
);

-- A device's own values.
CREATE TABLE device_settings (
    device_id TEXT PRIMARY KEY REFERENCES devices (device_id) ON DELETE CASCADE,
    -- Accent: one of the seven built-in names.
    accent_name TEXT CHECK (accent_name IN ('tide', 'ember', 'aurora', 'moss', 'blossom', 'cherry', 'graphite')),
    -- Looks.
    light_and_dark TEXT CHECK (light_and_dark IN ('follow_device', 'light', 'dark', 'time_of_day', 'room_light')),
    night_screen TEXT CHECK (night_screen IN ('clock', 'figure_asleep')),
    night_starts_at TEXT CHECK (night_starts_at GLOB '[0-2][0-9]:[0-5][0-9]' AND substr(night_starts_at, 1, 2) < '24'),
    night_ends_at TEXT CHECK (night_ends_at GLOB '[0-2][0-9]:[0-5][0-9]' AND substr(night_ends_at, 1, 2) < '24'),
    density TEXT CHECK (density IN ('compact', 'roomy')),
    glass_level TEXT CHECK (glass_level IN ('clear', 'thicker', 'solid')),
    see_through_launcher INTEGER CHECK (see_through_launcher IN (0, 1)),
    chat_text_size TEXT CHECK (chat_text_size IN ('small', 'medium', 'large')),
    call_text_line INTEGER CHECK (call_text_line IN (0, 1)),
    opening_screen TEXT,
    -- Sounds, vibration and motion.
    conversation_sounds INTEGER CHECK (conversation_sounds IN (0, 1)),
    other_sounds INTEGER CHECK (other_sounds IN (0, 1)),
    vibration TEXT CHECK (vibration IN ('on', 'off_in_conversation', 'off')),
    reduced_motion INTEGER CHECK (reduced_motion IN (0, 1)),
    volume_percent INTEGER CHECK (volume_percent BETWEEN 0 AND 100),
    brightness_percent INTEGER CHECK (brightness_percent BETWEEN 0 AND 100),
    -- Screens and conversations.
    card_large_seconds INTEGER CHECK (card_large_seconds >= 0),
    idle_figure_changes INTEGER CHECK (idle_figure_changes IN (0, 1)),
    conversation_close_seconds INTEGER CHECK (conversation_close_seconds >= 0),
    conversation_memory_seconds INTEGER CHECK (conversation_memory_seconds BETWEEN 0 AND 3600),
    -- Guests and notifications.
    guests_allowed INTEGER CHECK (guests_allowed IN (0, 1)),
    notification_main_action TEXT CHECK (notification_main_action IN ('open', 'acknowledge')),
    -- Wallpapers and the glance bar.
    wallpaper_gallery_id TEXT,
    pinned_glance_bar_kind TEXT CHECK (pinned_glance_bar_kind IN ('alarms', 'urgent_items', 'list')),
    pinned_glance_bar_list_id TEXT,
    -- Voice and language.
    wake_word_threshold REAL CHECK (wake_word_threshold BETWEEN 0 AND 1),
    interface_language TEXT
);

-- The lists a device's glance bars show, two at most.
CREATE TABLE device_glance_bar_lists (
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    list_position INTEGER NOT NULL CHECK (list_position IN (1, 2)),
    list_id TEXT NOT NULL,
    PRIMARY KEY (device_id, list_position)
);

-- The kinds of glance bar a device shows, in order.
CREATE TABLE device_glance_bar_kinds (
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    kind_position INTEGER NOT NULL CHECK (kind_position >= 1),
    glance_bar_kind TEXT NOT NULL CHECK (glance_bar_kind IN ('alarms', 'urgent_items', 'lists')),
    PRIMARY KEY (device_id, kind_position)
);

-- The four pinned areas of a device.
CREATE TABLE device_pinned_areas (
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    pin_position INTEGER NOT NULL CHECK (pin_position BETWEEN 1 AND 4),
    pinned_kind TEXT NOT NULL CHECK (pinned_kind IN ('area', 'list', 'module_screen')),
    pinned_key TEXT NOT NULL,
    PRIMARY KEY (device_id, pin_position)
);

-- How long a conversation is remembered, for one person on one device.
CREATE TABLE person_device_conversation_memory (
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    conversation_memory_seconds INTEGER NOT NULL CHECK (conversation_memory_seconds BETWEEN 0 AND 3600),
    PRIMARY KEY (person_id, device_id)
);

-- How long history is kept, per kind, for the household. Empty kept_days is forever.
CREATE TABLE household_history_retention (
    history_kind TEXT PRIMARY KEY,
    kept_days INTEGER CHECK (kept_days >= 0)
);

-- How long history is kept, per kind, for a person. Empty kept_days is forever.
CREATE TABLE person_history_retention (
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    history_kind TEXT NOT NULL,
    kept_days INTEGER CHECK (kept_days >= 0),
    PRIMARY KEY (person_id, history_kind)
);

-- The notification routing rules, in order. An empty owner_person_id is the
-- household's; an empty source_name is every source.
CREATE TABLE notification_routing_rules (
    rule_id TEXT PRIMARY KEY,
    rule_position INTEGER NOT NULL UNIQUE,
    owner_person_id TEXT REFERENCES people (person_id) ON DELETE CASCADE,
    source_name TEXT,
    arrival TEXT NOT NULL CHECK (arrival IN ('silent', 'sound', 'spoken'))
);

-- Where a rule sends: a device or a person, in order.
CREATE TABLE notification_routing_rule_targets (
    rule_id TEXT NOT NULL REFERENCES notification_routing_rules (rule_id) ON DELETE CASCADE,
    target_position INTEGER NOT NULL,
    target_device_id TEXT REFERENCES devices (device_id) ON DELETE CASCADE,
    target_person_id TEXT REFERENCES people (person_id) ON DELETE CASCADE,
    CHECK ((target_device_id IS NULL) <> (target_person_id IS NULL)),
    PRIMARY KEY (rule_id, target_position)
);

-- When a rule holds, a row per weekday a window holds. A rule with no windows holds always.
CREATE TABLE notification_routing_rule_windows (
    rule_id TEXT NOT NULL REFERENCES notification_routing_rules (rule_id) ON DELETE CASCADE,
    weekday TEXT NOT NULL CHECK (weekday IN ('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')),
    start_minute INTEGER NOT NULL CHECK (start_minute BETWEEN 0 AND 1439),
    end_minute INTEGER NOT NULL CHECK (end_minute BETWEEN 0 AND 1439),
    PRIMARY KEY (rule_id, weekday, start_minute)
);

-- A person's quiet hours, a row per weekday a window holds.
CREATE TABLE person_quiet_hours_windows (
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    weekday TEXT NOT NULL CHECK (weekday IN ('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')),
    start_minute INTEGER NOT NULL CHECK (start_minute BETWEEN 0 AND 1439),
    end_minute INTEGER NOT NULL CHECK (end_minute BETWEEN 0 AND 1439),
    PRIMARY KEY (person_id, weekday, start_minute)
);

-- A device's quiet hours, a row per weekday a window holds.
CREATE TABLE device_quiet_hours_windows (
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    weekday TEXT NOT NULL CHECK (weekday IN ('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')),
    start_minute INTEGER NOT NULL CHECK (start_minute BETWEEN 0 AND 1439),
    end_minute INTEGER NOT NULL CHECK (end_minute BETWEEN 0 AND 1439),
    PRIMARY KEY (device_id, weekday, start_minute)
);
