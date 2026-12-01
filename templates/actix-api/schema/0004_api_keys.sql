-- API keys (the hand-written `api_keys` feature, which `rok-data-sqlc.toml`
-- excludes from the generated API): only a hash of the key is kept. Every
-- request sending a key looks it up by its hash, and a user's active keys
-- are listed and counted.

CREATE TYPE api_key_scope AS ENUM ('read', 'write');

CREATE TABLE api_keys (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id),
    name TEXT NOT NULL,
    key_prefix TEXT NOT NULL,
    key_hash TEXT NOT NULL,
    scope api_key_scope NOT NULL DEFAULT 'read',
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX api_keys_key_hash_key ON api_keys (key_hash);

CREATE INDEX api_keys_user_id_active_idx ON api_keys (user_id) WHERE revoked_at IS NULL;
