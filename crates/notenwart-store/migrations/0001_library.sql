-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What notenwart keeps itself (docs/rfc/0001-on-kernoid-and-aktujo.md, "Data model"), for all of its features: works,
-- instruments, ensembles, programmes, markings, loans and guest links. Accounts, sessions and notifications are kernoid's,
-- files are aktujo's documents.
--
-- organisation: the id of kernoid's tenant. Documents, spaces and groups: aktujo's ids, as text.
-- Accounts are kernoid's ids and have no table here. Every column with one is named in ACCOUNTS (src/privacy.rs), so that
-- it is exported and erased; a test finds the ones that are not.

-- An organisation's library: the one space its music is in.
CREATE TABLE notenwart.libraries (
    organisation      uuid PRIMARY KEY,
    space             text NOT NULL UNIQUE,
    -- The group of the space with everyone who looks after the library: new documents are shown to it alone.
    staff             text NOT NULL,
    language          text NOT NULL CHECK (language IN ('en', 'de')),
    -- Pupils are often minors: the organisation decides whether pictures of people are shown.
    pictures          boolean NOT NULL DEFAULT true,
    -- Steps of setting up that admins tick off themselves; the others are seen from the data.
    steps_done        text[] NOT NULL DEFAULT '{}',
    created_at        timestamptz NOT NULL DEFAULT now()
);

-- Instruments, as the organisation names and orders them.

CREATE TABLE notenwart.instrument_families (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation  uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    sort          integer NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX instrument_families_name ON notenwart.instrument_families (organisation, lower(name));

CREATE TABLE notenwart.instruments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation   uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    -- A family with instruments stays; without an action, so that a library can go as a whole.
    family         uuid NOT NULL REFERENCES notenwart.instrument_families,
    name           text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    transposition  text,
    aliases        text[] NOT NULL DEFAULT '{}',
    sort           integer NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX instruments_name ON notenwart.instruments (organisation, lower(name));
CREATE INDEX instruments_family ON notenwart.instruments (family);

-- Works and their files.

CREATE TABLE notenwart.works (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation      uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 300),
    composer          text,
    arranger          text,
    lyricist          text,
    publisher         text,
    instrumentation   text,
    difficulty        smallint CHECK (difficulty BETWEEN 1 AND 6),
    duration_seconds  integer CHECK (duration_seconds >= 0),
    -- Where it was bought, under which licence.
    source            text,
    notes             text,
    tags              text[] NOT NULL DEFAULT '{}',
    -- Its number at the performing rights society.
    society_number    text,
    -- Where its paper is.
    archive_location  text,
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX works_title ON notenwart.works (organisation, lower(title));
CREATE INDEX works_tags ON notenwart.works USING gin (tags);

-- A PDF as it was uploaded.
CREATE TABLE notenwart.sources (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    work        uuid NOT NULL REFERENCES notenwart.works ON DELETE CASCADE,
    -- The same file for two works is one document: aktujo keeps the same bytes once in a space.
    document    text NOT NULL,
    file_name   text NOT NULL,
    -- The same file is refused twice for a work.
    sha256      bytea NOT NULL CHECK (length(sha256) = 32),
    pages       integer NOT NULL CHECK (pages > 0),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (work, sha256)
);
CREATE INDEX sources_document ON notenwart.sources (document);

-- Pages of a source in reading order, rendered into a document of their own.
CREATE TABLE notenwart.parts (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    work        uuid NOT NULL REFERENCES notenwart.works ON DELETE CASCADE,
    source      uuid NOT NULL REFERENCES notenwart.sources ON DELETE CASCADE,
    document    text NOT NULL UNIQUE,
    label       text NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    instrument  uuid REFERENCES notenwart.instruments ON DELETE SET NULL,
    number      smallint CHECK (number >= 1),
    pages       integer[] NOT NULL CHECK (cardinality(pages) > 0),
    created_at  timestamptz NOT NULL DEFAULT now(),
    -- When it was last rendered: copies on devices compare it.
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX parts_work ON notenwart.parts (work);
CREATE INDEX parts_source ON notenwart.parts (source);
CREATE INDEX parts_instrument ON notenwart.parts (instrument);

CREATE TABLE notenwart.recordings (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    work              uuid NOT NULL REFERENCES notenwart.works ON DELETE CASCADE,
    -- The same file for two works is one document.
    document          text NOT NULL,
    title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    -- The whole work, or one part or voice to practise with.
    kind              text NOT NULL CHECK (kind IN ('full', 'practice')),
    origin            text NOT NULL CHECK (origin IN ('recorded', 'generated')),
    -- Of a practice recording: its part, or an instrument and number (a choir's score has all voices in one part).
    part              uuid REFERENCES notenwart.parts ON DELETE SET NULL,
    instrument        uuid REFERENCES notenwart.instruments ON DELETE SET NULL,
    number            smallint CHECK (number >= 1),
    media_type        text NOT NULL,
    sha256            bytea NOT NULL CHECK (length(sha256) = 32),
    duration_seconds  real CHECK (duration_seconds >= 0),
    created_by        uuid,
    created_at        timestamptz NOT NULL DEFAULT now(),
    UNIQUE (work, sha256)
);
CREATE INDEX recordings_document ON notenwart.recordings (document);
CREATE INDEX recordings_part ON notenwart.recordings (part);
CREATE INDEX recordings_instrument ON notenwart.recordings (instrument);
CREATE INDEX recordings_created_by ON notenwart.recordings (created_by);

-- Ensembles.

CREATE TABLE notenwart.ensembles (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation  uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    description   text,
    -- An emoji on a colour, unless there is a logo.
    symbol        text CHECK (length(symbol) BETWEEN 1 AND 16),
    colour        text CHECK (colour ~ '^#[0-9a-fA-F]{6}$'),
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX ensembles_name ON notenwart.ensembles (organisation, lower(name));

-- Small pictures that say nothing about a person: here and not in the space, whose documents are music.

CREATE TABLE notenwart.logos (
    organisation  uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    -- None: the library's own.
    ensemble      uuid REFERENCES notenwart.ensembles ON DELETE CASCADE,
    media_type    text NOT NULL,
    bytes         bytea NOT NULL CHECK (length(bytes) <= 1048576),
    -- Another picture, another version: its address may be kept for good.
    version       text NOT NULL GENERATED ALWAYS AS (left(encode(sha256(bytes), 'hex'), 16)) STORED,
    UNIQUE NULLS NOT DISTINCT (organisation, ensemble)
);

CREATE TABLE notenwart.ensemble_members (
    ensemble    uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    account     uuid NOT NULL,
    leads       boolean NOT NULL DEFAULT false,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (ensemble, account)
);
CREATE INDEX ensemble_members_account ON notenwart.ensemble_members (account);

-- What a member plays there; without a number, every part of the instrument.
CREATE TABLE notenwart.ensemble_member_plays (
    ensemble    uuid NOT NULL,
    account     uuid NOT NULL,
    instrument  uuid NOT NULL REFERENCES notenwart.instruments ON DELETE CASCADE,
    number      smallint CHECK (number >= 1),
    FOREIGN KEY (ensemble, account) REFERENCES notenwart.ensemble_members ON DELETE CASCADE,
    UNIQUE NULLS NOT DISTINCT (ensemble, account, instrument, number)
);
CREATE INDEX ensemble_member_plays_instrument ON notenwart.ensemble_member_plays (instrument);

CREATE TABLE notenwart.ensemble_works (
    ensemble  uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    work      uuid NOT NULL REFERENCES notenwart.works ON DELETE CASCADE,
    added_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (ensemble, work)
);
CREATE INDEX ensemble_works_work ON notenwart.ensemble_works (work);

-- The groups of the space that parts are shown to: an ensemble's leaders (no instrument), and those who play an instrument
-- there with a number, or without one.
-- A row stays when its ensemble or instrument goes, until the group is removed from the space as well.
CREATE TABLE notenwart.ensemble_groups (
    space_group   text PRIMARY KEY,
    organisation  uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    ensemble      uuid NOT NULL,
    instrument    uuid,
    number        smallint CHECK (number >= 1),
    CHECK (instrument IS NOT NULL OR number IS NULL),
    UNIQUE NULLS NOT DISTINCT (organisation, ensemble, instrument, number)
);

-- One more part for one member, for as long as they are in the ensemble; it counts while the ensemble plays the work.
CREATE TABLE notenwart.part_grants (
    ensemble    uuid NOT NULL,
    account     uuid NOT NULL,
    part        uuid NOT NULL REFERENCES notenwart.parts ON DELETE CASCADE,
    granted_by  uuid,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (ensemble, account, part),
    FOREIGN KEY (ensemble, account) REFERENCES notenwart.ensemble_members ON DELETE CASCADE
);
CREATE INDEX part_grants_part ON notenwart.part_grants (part);
CREATE INDEX part_grants_granted_by ON notenwart.part_grants (granted_by);

-- Who sees which part through which ensemble: whoever leads it (`leads`) every part of its works; everyone in it
-- (`plays`) those for what they play there – the same number, or either side has none – and those they were granted. That
-- leading takes a role as well is for whoever asks to add: roles are aktujo's.
CREATE VIEW notenwart.visible_parts AS
SELECT m.account, m.ensemble, p.work, p.id AS part, m.leads,
       EXISTS (SELECT FROM notenwart.ensemble_member_plays o
               WHERE o.ensemble = m.ensemble AND o.account = m.account AND o.instrument = p.instrument
                 AND (o.number IS NULL OR p.number IS NULL OR o.number = p.number))
       OR EXISTS (SELECT FROM notenwart.part_grants g
                  WHERE g.ensemble = m.ensemble AND g.account = m.account AND g.part = p.id) AS plays
FROM notenwart.ensemble_members m
     JOIN notenwart.ensemble_works e ON e.ensemble = m.ensemble
     JOIN notenwart.parts p ON p.work = e.work;

-- Documents nothing here names any more: they go into the bin of the space, and after a while for good.
CREATE TABLE notenwart.binned (
    document      text PRIMARY KEY,
    organisation  uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    -- Whether it was put there. Taken out again in aktujo, it stays out.
    is_there      boolean NOT NULL DEFAULT false,
    since         timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX binned_organisation ON notenwart.binned (organisation, since);

-- Programmes.

CREATE TABLE notenwart.programmes (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    ensemble    uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    name        text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    date        date,
    start_time  time,
    venue       text,
    notes       text,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id, ensemble)
);
CREATE INDEX programmes_ensemble ON notenwart.programmes (ensemble, date);

-- A work, or a break with a label (interval, speech), in one order. The works are the ensemble's: one it no longer plays
-- leaves its programmes.
CREATE TABLE notenwart.programme_items (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    programme         uuid NOT NULL,
    ensemble          uuid NOT NULL,
    position          integer NOT NULL,
    work              uuid,
    label             text CHECK (length(label) BETWEEN 1 AND 120),
    -- Of a break; a work has its own.
    duration_seconds  integer CHECK (duration_seconds BETWEEN 0 AND 86400),
    note              text,
    CHECK ((work IS NULL) <> (label IS NULL)),
    CHECK (work IS NULL OR duration_seconds IS NULL),
    FOREIGN KEY (programme, ensemble) REFERENCES notenwart.programmes (id, ensemble) ON DELETE CASCADE,
    FOREIGN KEY (ensemble, work) REFERENCES notenwart.ensemble_works ON DELETE CASCADE,
    UNIQUE (programme, position) DEFERRABLE INITIALLY DEFERRED,
    UNIQUE (programme, work)
);
CREATE INDEX programme_items_work ON notenwart.programme_items (ensemble, work);

-- Markings: strokes by page, in coordinates of the page.

CREATE TABLE notenwart.annotations (
    account     uuid NOT NULL,
    part        uuid NOT NULL REFERENCES notenwart.parts ON DELETE CASCADE,
    pages       jsonb NOT NULL DEFAULT '{}',
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (account, part)
);
CREATE INDEX annotations_part ON notenwart.annotations (part);

-- Those of an ensemble's leaders for everyone who plays the part there.
CREATE TABLE notenwart.shared_annotations (
    ensemble     uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    part         uuid NOT NULL REFERENCES notenwart.parts ON DELETE CASCADE,
    pages        jsonb NOT NULL DEFAULT '{}',
    updated_by   uuid,
    updated_at   timestamptz NOT NULL DEFAULT now(),
    -- Players hear of changes now and then, not after every stroke.
    notified_at  timestamptz,
    PRIMARY KEY (ensemble, part)
);
CREATE INDEX shared_annotations_part ON notenwart.shared_annotations (part);
CREATE INDEX shared_annotations_updated_by ON notenwart.shared_annotations (updated_by);

-- What people are not told yet: new parts, changed programmes, what leaders wrote on parts. It waits a little, so that
-- twenty new parts are one notice.
CREATE TABLE notenwart.news (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    kind       text NOT NULL CHECK (kind IN ('parts', 'programme', 'markings')),
    ensemble   uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    part       uuid REFERENCES notenwart.parts ON DELETE CASCADE,
    programme  uuid REFERENCES notenwart.programmes ON DELETE CASCADE,
    -- Who did it, and needs not be told.
    by_whom    uuid,
    -- For one person alone: a part given to them.
    recipient  uuid,
    first      timestamptz NOT NULL DEFAULT now(),
    last       timestamptz NOT NULL DEFAULT now(),
    CHECK (CASE kind WHEN 'programme' THEN part IS NULL AND programme IS NOT NULL
                     ELSE part IS NOT NULL AND programme IS NULL END),
    UNIQUE NULLS NOT DISTINCT (kind, ensemble, part, programme, recipient)
);
CREATE INDEX news_ensemble ON notenwart.news (ensemble);
CREATE INDEX news_part ON notenwart.news (part);
CREATE INDEX news_programme ON notenwart.news (programme);

-- Printed parts lent.
CREATE TABLE notenwart.loans (
    id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    organisation         uuid NOT NULL REFERENCES notenwart.libraries ON DELETE CASCADE,
    work                 uuid NOT NULL REFERENCES notenwart.works ON DELETE CASCADE,
    -- As written: "Trompete 2", "complete set".
    item                 text NOT NULL CHECK (length(item) BETWEEN 1 AND 120),
    quantity             integer NOT NULL DEFAULT 1 CHECK (quantity BETWEEN 1 AND 999),
    -- An account of the organisation, or someone else; the name is the one written then.
    borrower             uuid,
    borrower_name        text NOT NULL CHECK (length(borrower_name) BETWEEN 1 AND 120),
    lent_on              date NOT NULL DEFAULT current_date,
    due_on               date,
    returned_on          date,
    note                 text,
    reminded_at          timestamptz,
    overdue_reminded_at  timestamptz,
    created_at           timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX loans_open ON notenwart.loans (organisation) WHERE returned_on IS NULL;
CREATE INDEX loans_work ON notenwart.loans (work);
CREATE INDEX loans_borrower ON notenwart.loans (borrower);

-- Parts for someone without an account, until a day. The token is shown once and kept as a hash.
CREATE TABLE notenwart.guest_links (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    ensemble              uuid NOT NULL REFERENCES notenwart.ensembles ON DELETE CASCADE,
    -- Whom it is for, as the leaders call them.
    name                  text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    token_hash            bytea NOT NULL UNIQUE,
    expires_on            date NOT NULL,
    created_by            uuid,
    created_at            timestamptz NOT NULL DEFAULT now(),
    revoked_at            timestamptz,
    last_used_at          timestamptz,
    expiring_notified_at  timestamptz
);
CREATE INDEX guest_links_ensemble ON notenwart.guest_links (ensemble);
CREATE INDEX guest_links_created_by ON notenwart.guest_links (created_by);

CREATE TABLE notenwart.guest_link_parts (
    link  uuid NOT NULL REFERENCES notenwart.guest_links ON DELETE CASCADE,
    part  uuid NOT NULL REFERENCES notenwart.parts ON DELETE CASCADE,
    PRIMARY KEY (link, part)
);
CREATE INDEX guest_link_parts_part ON notenwart.guest_link_parts (part);

-- Lets the role the server works as read and write the tables, but not change them. Called after every migration.
CREATE FUNCTION notenwart.let_use(role text) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format('GRANT USAGE ON SCHEMA notenwart TO %I', role);
    EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA notenwart TO %I', role);
    EXECUTE format('REVOKE INSERT, UPDATE, DELETE ON notenwart._sqlx_migrations FROM %I', role);
END $$;
REVOKE ALL ON FUNCTION notenwart.let_use(text) FROM PUBLIC;
