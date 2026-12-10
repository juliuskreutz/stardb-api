-- Store each UID's pulls per banner as one row of parallel arrays sorted by pull ID.
-- Item columns lose their catalog FKs; imports only write items resolved from the catalog.
SET LOCAL work_mem = '256MB';

CREATE TABLE gi_wishes_beginner_lists (
    uid integer PRIMARY KEY REFERENCES gi_profiles(uid) ON UPDATE CASCADE ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    weapons integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO gi_wishes_beginner_lists (uid, ids, characters, weapons, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(weapon ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    gi_wishes_beginner
GROUP BY
    uid;

DROP TABLE gi_wishes_beginner;

ALTER TABLE gi_wishes_beginner_lists RENAME TO gi_wishes_beginner;

ALTER INDEX gi_wishes_beginner_lists_pkey RENAME TO gi_wishes_beginner_pkey;

ALTER TABLE gi_wishes_beginner RENAME CONSTRAINT gi_wishes_beginner_lists_uid_fkey TO gi_wishes_beginner_uid_fkey;

CREATE TABLE gi_wishes_standard_lists (
    uid integer PRIMARY KEY REFERENCES gi_profiles(uid) ON UPDATE CASCADE ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    weapons integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO gi_wishes_standard_lists (uid, ids, characters, weapons, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(weapon ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    gi_wishes_standard
GROUP BY
    uid;

DROP TABLE gi_wishes_standard;

ALTER TABLE gi_wishes_standard_lists RENAME TO gi_wishes_standard;

ALTER INDEX gi_wishes_standard_lists_pkey RENAME TO gi_wishes_standard_pkey;

ALTER TABLE gi_wishes_standard RENAME CONSTRAINT gi_wishes_standard_lists_uid_fkey TO gi_wishes_standard_uid_fkey;

CREATE TABLE gi_wishes_character_lists (
    uid integer PRIMARY KEY REFERENCES gi_profiles(uid) ON UPDATE CASCADE ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    weapons integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO gi_wishes_character_lists (uid, ids, characters, weapons, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(weapon ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    gi_wishes_character
GROUP BY
    uid;

DROP TABLE gi_wishes_character;

ALTER TABLE gi_wishes_character_lists RENAME TO gi_wishes_character;

ALTER INDEX gi_wishes_character_lists_pkey RENAME TO gi_wishes_character_pkey;

ALTER TABLE gi_wishes_character RENAME CONSTRAINT gi_wishes_character_lists_uid_fkey TO gi_wishes_character_uid_fkey;

CREATE TABLE gi_wishes_weapon_lists (
    uid integer PRIMARY KEY REFERENCES gi_profiles(uid) ON UPDATE CASCADE ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    weapons integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO gi_wishes_weapon_lists (uid, ids, characters, weapons, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(weapon ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    gi_wishes_weapon
GROUP BY
    uid;

DROP TABLE gi_wishes_weapon;

ALTER TABLE gi_wishes_weapon_lists RENAME TO gi_wishes_weapon;

ALTER INDEX gi_wishes_weapon_lists_pkey RENAME TO gi_wishes_weapon_pkey;

ALTER TABLE gi_wishes_weapon RENAME CONSTRAINT gi_wishes_weapon_lists_uid_fkey TO gi_wishes_weapon_uid_fkey;

CREATE TABLE gi_wishes_chronicled_lists (
    uid integer PRIMARY KEY REFERENCES gi_profiles(uid) ON UPDATE CASCADE ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    weapons integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO gi_wishes_chronicled_lists (uid, ids, characters, weapons, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(weapon ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    gi_wishes_chronicled
GROUP BY
    uid;

DROP TABLE gi_wishes_chronicled;

ALTER TABLE gi_wishes_chronicled_lists RENAME TO gi_wishes_chronicled;

ALTER INDEX gi_wishes_chronicled_lists_pkey RENAME TO gi_wishes_chronicled_pkey;

ALTER TABLE gi_wishes_chronicled RENAME CONSTRAINT gi_wishes_chronicled_lists_uid_fkey TO gi_wishes_chronicled_uid_fkey;
