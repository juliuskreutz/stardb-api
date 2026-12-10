-- One row per UID holds parallel arrays sorted by pull ID. New IDs are added;
-- an existing unofficial pull is replaced only by an official one, as before.
INSERT INTO zzz_signals_w_engine_reverberation AS l (uid, ids, characters, w_engines, timestamps, officials)
SELECT
    n.uid,
    array_agg(n.id ORDER BY n.id),
    array_agg(n.character ORDER BY n.id),
    array_agg(n.w_engine ORDER BY n.id),
    array_agg(n.timestamp ORDER BY n.id),
    array_agg(n.official ORDER BY n.id)
FROM (
    SELECT DISTINCT ON (uid, id)
        *
    FROM
        UNNEST($1::bigint[], $2::integer[], $3::integer[], $4::integer[], $5::timestamp[], $6::boolean[])
            AS n (id, uid, character, w_engine, timestamp, official)
    ORDER BY
        uid,
        id,
        official DESC) AS n
GROUP BY
    n.uid
ON CONFLICT (uid)
    DO UPDATE SET
        (ids, characters, w_engines, timestamps, officials) = (
            SELECT
                array_agg(m.id ORDER BY m.id),
                array_agg(m.character ORDER BY m.id),
                array_agg(m.w_engine ORDER BY m.id),
                array_agg(m.timestamp ORDER BY m.id),
                array_agg(m.official ORDER BY m.id)
            FROM (
                SELECT
                    COALESCE(o.id, e.id) AS id,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.character ELSE o.character END AS character,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.w_engine ELSE o.w_engine END AS w_engine,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.timestamp ELSE o.timestamp END AS timestamp,
                    COALESCE(o.official, FALSE) OR COALESCE(e.official, FALSE) AS official
                FROM
                    unnest(l.ids, l.characters, l.w_engines, l.timestamps, l.officials) AS o (id, character, w_engine, timestamp, official)
                    FULL JOIN unnest(EXCLUDED.ids, EXCLUDED.characters, EXCLUDED.w_engines, EXCLUDED.timestamps, EXCLUDED.officials) AS e (id, character, w_engine, timestamp, official) ON o.id = e.id) AS m);
