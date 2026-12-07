-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Monitoring tokens: a token for a monitoring tool (a status page, a dashboard tile) that may read the organisation's
-- counts and nothing else. Only the hash of the token is stored; it is shown once, when an admin makes it.

CREATE TABLE monitoring_tokens (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organization_id  uuid NOT NULL REFERENCES organizations ON DELETE CASCADE,
    -- What it is for, as the admin calls it ("Homepage tile").
    name             text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    token_hash       bytea NOT NULL UNIQUE,
    created_by       uuid REFERENCES users ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    -- Written at most once an hour, so a tool that asks every few seconds does not write every time.
    last_used_at     timestamptz,
    revoked_at       timestamptz
);
CREATE INDEX monitoring_tokens_organization ON monitoring_tokens (organization_id);
