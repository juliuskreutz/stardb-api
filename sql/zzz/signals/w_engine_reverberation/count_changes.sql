-- Counts pulls that set_all will insert or upgrade, and locks the UIDs' existing
-- lists so the count matches the write that follows in the same transaction.
-- Arrays cannot carry item FKs, so unknown items are counted here and rejected.
WITH n AS (
    SELECT DISTINCT ON (uid, id)
        *
    FROM
        UNNEST($1::bigint[], $2::integer[], $3::integer[], $4::integer[], $5::timestamp[], $6::boolean[])
            AS n (id, uid, character, w_engine, timestamp, official)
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
            zzz_signals_w_engine_reverberation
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
                    zzz_characters
                WHERE
                    id = n.character))
            OR (n.w_engine IS NOT NULL
                AND NOT EXISTS (
                    SELECT
                    FROM
                        zzz_w_engines
                    WHERE
                        id = n.w_engine))) AS "unknown_items!";
