-- Store each user's completed achievements per game as one sorted int[] row.
-- IDs lose their catalog FK; catalog achievements are never deleted, and percent reads join the catalog.
SET LOCAL work_mem = '256MB';

CREATE TABLE users_achievements_completed_lists (
    username text PRIMARY KEY REFERENCES users (username) ON UPDATE CASCADE ON DELETE CASCADE,
    completed_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids integer[] NOT NULL
);

INSERT INTO users_achievements_completed_lists (username, ids)
SELECT
    username,
    array_agg(id ORDER BY id)
FROM
    users_achievements_completed
GROUP BY
    username;

DROP TABLE users_achievements_completed;

ALTER TABLE users_achievements_completed_lists RENAME TO users_achievements_completed;

ALTER INDEX users_achievements_completed_lists_pkey RENAME TO users_achievements_completed_pkey;

ALTER TABLE users_achievements_completed RENAME CONSTRAINT users_achievements_completed_lists_username_fkey TO users_achievements_completed_username_fkey;


CREATE TABLE gi_users_achievements_completed_lists (
    username text PRIMARY KEY REFERENCES users (username) ON UPDATE CASCADE ON DELETE CASCADE,
    completed_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids integer[] NOT NULL
);

INSERT INTO gi_users_achievements_completed_lists (username, ids)
SELECT
    username,
    array_agg(id ORDER BY id)
FROM
    gi_users_achievements_completed
GROUP BY
    username;

DROP TABLE gi_users_achievements_completed;

ALTER TABLE gi_users_achievements_completed_lists RENAME TO gi_users_achievements_completed;

ALTER INDEX gi_users_achievements_completed_lists_pkey RENAME TO gi_users_achievements_completed_pkey;

ALTER TABLE gi_users_achievements_completed RENAME CONSTRAINT gi_users_achievements_completed_lists_username_fkey TO gi_users_achievements_completed_username_fkey;

CREATE TABLE zzz_users_achievements_completed_lists (
    username text PRIMARY KEY REFERENCES users (username) ON UPDATE CASCADE ON DELETE CASCADE,
    completed_count integer NOT NULL GENERATED ALWAYS AS (cardinality(ids)) STORED,
    ids integer[] NOT NULL
);

INSERT INTO zzz_users_achievements_completed_lists (username, ids)
SELECT
    username,
    array_agg(id ORDER BY id)
FROM
    zzz_users_achievements_completed
GROUP BY
    username;

DROP TABLE zzz_users_achievements_completed;

ALTER TABLE zzz_users_achievements_completed_lists RENAME TO zzz_users_achievements_completed;

ALTER INDEX zzz_users_achievements_completed_lists_pkey RENAME TO zzz_users_achievements_completed_pkey;

ALTER TABLE zzz_users_achievements_completed RENAME CONSTRAINT zzz_users_achievements_completed_lists_username_fkey TO zzz_users_achievements_completed_username_fkey;
