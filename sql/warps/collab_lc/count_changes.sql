-- Counts pulls that set_all will insert or upgrade, and locks the UIDs' existing
-- lists so the count matches the write that follows in the same transaction.
-- Arrays cannot carry item FKs, so unknown items are counted here and rejected.
WITH n AS (
    SELECT DISTINCT ON (uid, id)
        *
    FROM
        UNNEST($1::bigint[], $2::integer[], $3::integer[], $4::integer[], $5::timestamp[], $6::boolean[])
            AS n (id, uid, character, light_cone, timestamp, official)
    ORDER BY
        uid,
        id,
        official DESC
),
o AS (
    SELECT
        l.uid,
        p.id,
        p.official
    FROM (
        SELECT
            uid,
            ids,
            officials
        FROM
            warps_collab_lc
        WHERE
            uid IN (
                SELECT
                    uid
                FROM
                    n)
        ORDER BY
            uid
        FOR UPDATE) AS l
        CROSS JOIN LATERAL unnest(l.ids, l.officials) AS p (id, official)
)
SELECT
    (
        SELECT
            count(*)
        FROM
            n
            LEFT JOIN o ON o.uid = n.uid
                AND o.id = n.id
        WHERE
            o.id IS NULL
            OR (n.official AND NOT o.official)) AS "count!",
    (
        SELECT
            count(*)
        FROM
            n
        WHERE (n.character IS NOT NULL
            AND NOT EXISTS (
                SELECT
                FROM
                    characters
                WHERE
                    id = n.character))
            OR (n.light_cone IS NOT NULL
                AND NOT EXISTS (
                    SELECT
                    FROM
                        light_cones
                    WHERE
                        id = n.light_cone))) AS "unknown_items!";
