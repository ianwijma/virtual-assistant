-- When a personal web app hears the wake word. One row at most; no row means how
-- a web app starts: never. Kept in this browser only, and it goes with the sign-in.
CREATE TABLE web_app_listening_setting (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- 1 when it hears the wake word while its page is open and in view.
    while_page_in_view INTEGER NOT NULL CHECK (while_page_in_view IN (0, 1)),
    -- When the person last changed it, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);
