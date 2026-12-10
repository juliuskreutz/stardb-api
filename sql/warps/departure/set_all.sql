-- One row per UID holds parallel arrays sorted by pull ID. New IDs are added;
-- an existing unofficial pull is replaced only by an official one, as before.
INSERT INTO warps_departure AS l (uid, ids, characters, light_cones, timestamps, officials)
SELECT
    n.uid,
    array_agg(n.id ORDER BY n.id),
    array_agg(n.character ORDER BY n.id),
    array_agg(n.light_cone ORDER BY n.id),
    array_agg(n.timestamp ORDER BY n.id),
    array_agg(n.official ORDER BY n.id)
FROM (
    SELECT DISTINCT ON (uid, id)
        *
    FROM
        UNNEST($1::bigint[], $2::integer[], $3::integer[], $4::integer[], $5::timestamp[], $6::boolean[])
            AS n (id, uid, character, light_cone, timestamp, official)
    ORDER BY
        uid,
        id,
        official DESC) AS n
GROUP BY
    n.uid
ON CONFLICT (uid)
    DO UPDATE SET
        (ids, characters, light_cones, timestamps, officials) = (
            SELECT
                array_agg(m.id ORDER BY m.id),
                array_agg(m.character ORDER BY m.id),
                array_agg(m.light_cone ORDER BY m.id),
                array_agg(m.timestamp ORDER BY m.id),
                array_agg(m.official ORDER BY m.id)
            FROM (
                SELECT
                    COALESCE(o.id, e.id) AS id,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.character ELSE o.character END AS character,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.light_cone ELSE o.light_cone END AS light_cone,
                    CASE WHEN o.id IS NULL OR (e.official AND NOT o.official) THEN e.timestamp ELSE o.timestamp END AS timestamp,
                    COALESCE(o.official, FALSE) OR COALESCE(e.official, FALSE) AS official
                FROM
                    unnest(l.ids, l.characters, l.light_cones, l.timestamps, l.officials) AS o (id, character, light_cone, timestamp, official)
                    FULL JOIN unnest(EXCLUDED.ids, EXCLUDED.characters, EXCLUDED.light_cones, EXCLUDED.timestamps, EXCLUDED.officials) AS e (id, character, light_cone, timestamp, official) ON o.id = e.id) AS m);
