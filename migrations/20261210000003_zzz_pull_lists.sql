-- Store each UID's pulls per banner as one row of parallel arrays sorted by pull ID.
-- Item columns lose their catalog FKs; imports only write items resolved from the catalog.
SET LOCAL work_mem = '256MB';

CREATE TABLE zzz_signals_standard_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_standard_lists (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_standard
GROUP BY
    uid;

DROP TABLE zzz_signals_standard;

ALTER TABLE zzz_signals_standard_lists RENAME TO zzz_signals_standard;

ALTER INDEX zzz_signals_standard_lists_pkey RENAME TO zzz_signals_standard_pkey;

ALTER TABLE zzz_signals_standard RENAME CONSTRAINT zzz_signals_standard_lists_uid_fkey TO zzz_signals_standard_uid_fkey;

CREATE TABLE zzz_signals_special_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_special_lists (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_special
GROUP BY
    uid;

DROP TABLE zzz_signals_special;

ALTER TABLE zzz_signals_special_lists RENAME TO zzz_signals_special;

ALTER INDEX zzz_signals_special_lists_pkey RENAME TO zzz_signals_special_pkey;

ALTER TABLE zzz_signals_special RENAME CONSTRAINT zzz_signals_special_lists_uid_fkey TO zzz_signals_special_uid_fkey;

CREATE TABLE zzz_signals_w_engine_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_w_engine_lists (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_w_engine
GROUP BY
    uid;

DROP TABLE zzz_signals_w_engine;

ALTER TABLE zzz_signals_w_engine_lists RENAME TO zzz_signals_w_engine;

ALTER INDEX zzz_signals_w_engine_lists_pkey RENAME TO zzz_signals_w_engine_pkey;

ALTER TABLE zzz_signals_w_engine RENAME CONSTRAINT zzz_signals_w_engine_lists_uid_fkey TO zzz_signals_w_engine_uid_fkey;

CREATE TABLE zzz_signals_exclusive_rescreening_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_exclusive_rescreening_lists (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_exclusive_rescreening
GROUP BY
    uid;

DROP TABLE zzz_signals_exclusive_rescreening;

ALTER TABLE zzz_signals_exclusive_rescreening_lists RENAME TO zzz_signals_exclusive_rescreening;

ALTER INDEX zzz_signals_exclusive_rescreening_lists_pkey RENAME TO zzz_signals_exclusive_rescreening_pkey;

ALTER TABLE zzz_signals_exclusive_rescreening RENAME CONSTRAINT zzz_signals_exclusive_rescreening_lists_uid_fkey TO zzz_signals_exclusive_rescreening_uid_fkey;

CREATE TABLE zzz_signals_w_engine_reverberation_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_w_engine_reverberation_lists (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_w_engine_reverberation
GROUP BY
    uid;

DROP TABLE zzz_signals_w_engine_reverberation;

ALTER TABLE zzz_signals_w_engine_reverberation_lists RENAME TO zzz_signals_w_engine_reverberation;

ALTER INDEX zzz_signals_w_engine_reverberation_lists_pkey RENAME TO zzz_signals_w_engine_reverberation_pkey;

ALTER TABLE zzz_signals_w_engine_reverberation RENAME CONSTRAINT zzz_signals_w_engine_reverberation_lists_uid_fkey TO zzz_signals_w_engine_reverberation_uid_fkey;

CREATE TABLE zzz_signals_bangboo_lists (
    uid integer PRIMARY KEY REFERENCES zzz_uids(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    bangboos integer[] NOT NULL,
    w_engines integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO zzz_signals_bangboo_lists (uid, ids, bangboos, w_engines, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(bangboo ORDER BY id),
    array_agg(w_engine ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    zzz_signals_bangboo
GROUP BY
    uid;

DROP TABLE zzz_signals_bangboo;

ALTER TABLE zzz_signals_bangboo_lists RENAME TO zzz_signals_bangboo;

ALTER INDEX zzz_signals_bangboo_lists_pkey RENAME TO zzz_signals_bangboo_pkey;

ALTER TABLE zzz_signals_bangboo RENAME CONSTRAINT zzz_signals_bangboo_lists_uid_fkey TO zzz_signals_bangboo_uid_fkey;
