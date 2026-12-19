-- The vendors' AI tools (Claude Code and Codex) installed on the server. One row
-- per installed tool. An install or a sign-in in progress is kept in memory only
-- and is not stored here.
CREATE TABLE vendor_tool_installs (
    -- `claude_code` or `codex`.
    tool_name TEXT PRIMARY KEY,
    -- The release that is installed, such as `2.1.348`.
    installed_version TEXT NOT NULL,
    -- The tool's program, inside the data folder.
    binary_path TEXT NOT NULL,
    -- The SHA-256 of the downloaded release file (an archive, or the program
    -- itself), in lower-case hex.
    download_sha256 TEXT NOT NULL,
    -- When the install finished, in milliseconds since 1970.
    installed_at INTEGER NOT NULL
);
