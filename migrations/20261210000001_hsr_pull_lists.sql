-- Store each UID's pulls per banner as one row of parallel arrays sorted by pull ID.
-- Item columns lose their catalog FKs; imports only write items resolved from the catalog.
SET LOCAL work_mem = '256MB';

CREATE TABLE warps_departure_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_departure_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_departure
GROUP BY
    uid;

DROP TABLE warps_departure;

ALTER TABLE warps_departure_lists RENAME TO warps_departure;

ALTER INDEX warps_departure_lists_pkey RENAME TO warps_departure_pkey;

ALTER TABLE warps_departure RENAME CONSTRAINT warps_departure_lists_uid_fkey TO warps_departure_uid_fkey;

CREATE TABLE warps_standard_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_standard_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_standard
GROUP BY
    uid;

DROP TABLE warps_standard;

ALTER TABLE warps_standard_lists RENAME TO warps_standard;

ALTER INDEX warps_standard_lists_pkey RENAME TO warps_standard_pkey;

ALTER TABLE warps_standard RENAME CONSTRAINT warps_standard_lists_uid_fkey TO warps_standard_uid_fkey;

CREATE TABLE warps_special_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_special_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_special
GROUP BY
    uid;

DROP TABLE warps_special;

ALTER TABLE warps_special_lists RENAME TO warps_special;

ALTER INDEX warps_special_lists_pkey RENAME TO warps_special_pkey;

ALTER TABLE warps_special RENAME CONSTRAINT warps_special_lists_uid_fkey TO warps_special_uid_fkey;

CREATE TABLE warps_lc_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_lc_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_lc
GROUP BY
    uid;

DROP TABLE warps_lc;

ALTER TABLE warps_lc_lists RENAME TO warps_lc;

ALTER INDEX warps_lc_lists_pkey RENAME TO warps_lc_pkey;

ALTER TABLE warps_lc RENAME CONSTRAINT warps_lc_lists_uid_fkey TO warps_lc_uid_fkey;

CREATE TABLE warps_collab_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_collab_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_collab
GROUP BY
    uid;

DROP TABLE warps_collab;

ALTER TABLE warps_collab_lists RENAME TO warps_collab;

ALTER INDEX warps_collab_lists_pkey RENAME TO warps_collab_pkey;

ALTER TABLE warps_collab RENAME CONSTRAINT warps_collab_lists_uid_fkey TO warps_collab_uid_fkey;

CREATE TABLE warps_collab_lc_lists (
    uid integer PRIMARY KEY REFERENCES mihomo(uid) ON DELETE CASCADE,
    pull_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids bigint[] NOT NULL,
    characters integer[] NOT NULL,
    light_cones integer[] NOT NULL,
    timestamps timestamptz[] NOT NULL,
    officials boolean[] NOT NULL
);

INSERT INTO warps_collab_lc_lists (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    uid,
    array_agg(id ORDER BY id),
    array_agg(character ORDER BY id),
    array_agg(light_cone ORDER BY id),
    array_agg(timestamp ORDER BY id),
    array_agg(official ORDER BY id)
FROM
    warps_collab_lc
GROUP BY
    uid;

DROP TABLE warps_collab_lc;

ALTER TABLE warps_collab_lc_lists RENAME TO warps_collab_lc;

ALTER INDEX warps_collab_lc_lists_pkey RENAME TO warps_collab_lc_pkey;

ALTER TABLE warps_collab_lc RENAME CONSTRAINT warps_collab_lc_lists_uid_fkey TO warps_collab_lc_uid_fkey;
