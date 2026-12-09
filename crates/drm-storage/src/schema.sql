CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    definition TEXT NOT NULL
);
CREATE TABLE sessions (
    id TEXT PRIMARY KEY NOT NULL
);
CREATE TABLE generations (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL REFERENCES sessions(id),
    prompt TEXT NOT NULL,
    snapshot TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('created','streaming','completed','cancelled','failed','interrupted')),
    persisted_seq TEXT NOT NULL DEFAULT '0',
    bytes_written INTEGER NOT NULL DEFAULT 0 CHECK(bytes_written >= 0)
);
CREATE TABLE checkpoints (
    generation_id TEXT NOT NULL REFERENCES generations(id),
    seq TEXT NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (generation_id, seq)
);
CREATE TABLE operations (
    caller_id TEXT NOT NULL,
    operation_id TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY(caller_id, operation_id)
);
