-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH bangboo_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            zzz_bangboos
),
w_engine_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            zzz_w_engines
)
SELECT
    NULL::integer AS character,
    p.bangboo,
    p.w_engine,
    COALESCE(bangboo_info.rarity, w_engine_info.rarity) AS rarity,
    p.timestamp AS "timestamp!"
FROM
    zzz_signals_bangboo AS l
    CROSS JOIN LATERAL unnest(l.ids, l.bangboos, l.w_engines, l.timestamps, l.officials) AS p (id, bangboo, w_engine, timestamp, official)
    LEFT JOIN bangboo_info ON bangboo_info.id = p.bangboo
    LEFT JOIN w_engine_info ON w_engine_info.id = p.w_engine
WHERE
    l.uid = $1
ORDER BY
    p.id;
