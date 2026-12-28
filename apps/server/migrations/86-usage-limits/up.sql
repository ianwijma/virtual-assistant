-- When the admins are warned about the limits of outside services. One row at most.
-- What the services tell is not kept: it is asked again after a restart.
CREATE TABLE usage_limit_settings (
    settings_row INTEGER PRIMARY KEY NOT NULL CHECK (settings_row = 1),
    -- From which percentage a limit is near. NULL: only a limit that is reached warns.
    warn_at_percent INTEGER CHECK (warn_at_percent BETWEEN 1 AND 99)
);

INSERT INTO usage_limit_settings (settings_row, warn_at_percent) VALUES (1, 80);

-- For a service that tells only what is left: below which amount the admins are warned.
-- No row: no warning before it is empty.
CREATE TABLE usage_balance_warnings (
    service_name TEXT PRIMARY KEY NOT NULL,
    -- In what the service counts, such as dollars or credits.
    warn_below_amount REAL NOT NULL CHECK (warn_below_amount > 0)
);

-- The limits the admins were told about, so that nobody is told twice, also after a
-- restart. A row goes when its limit starts again or is well below the warning.
CREATE TABLE usage_limit_notices (
    service_name TEXT NOT NULL,
    -- The service's limit, such as `five_hour`.
    limit_key TEXT NOT NULL,
    -- `near` was told, or `reached`, which also covers `near`.
    notice_level TEXT NOT NULL CHECK (notice_level IN ('near', 'reached')),
    -- When the limit would start again, as told then, in milliseconds since 1970.
    -- NULL: the service did not tell.
    starts_again_at INTEGER,
    PRIMARY KEY (service_name, limit_key)
);
