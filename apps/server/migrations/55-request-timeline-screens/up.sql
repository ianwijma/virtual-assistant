-- The cards an assistant showed in a voice request, one row each. No text.

CREATE TABLE request_timeline_screens (
    -- The request's timeline.
    request_timeline_id INTEGER NOT NULL
        REFERENCES request_timelines (request_timeline_id) ON DELETE CASCADE,
    -- 1 for the first card of the request.
    screen_number INTEGER NOT NULL,
    -- How many times the model wrote it before it checked out.
    rounds_needed INTEGER NOT NULL CHECK (rounds_needed >= 1),
    -- When it was shown, in milliseconds since the request's first step.
    shown_at_ms INTEGER NOT NULL,
    PRIMARY KEY (request_timeline_id, screen_number)
);
