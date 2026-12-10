-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH bangboo_info AS MATERIALIZED (
        SELECT
            zzz_bangboos.id,
            zzz_bangboos.rarity,
            zzz_bangboos_text.name
        FROM
            zzz_bangboos
            LEFT JOIN zzz_bangboos_text ON zzz_bangboos_text.id = zzz_bangboos.id
                AND zzz_bangboos_text.language = $2
),
w_engine_info AS MATERIALIZED (
        SELECT
            zzz_w_engines.id,
            zzz_w_engines.rarity,
            zzz_w_engines_text.name
        FROM
            zzz_w_engines
            LEFT JOIN zzz_w_engines_text ON zzz_w_engines_text.id = zzz_w_engines.id
                AND zzz_w_engines_text.language = $2
)
SELECT
    p.id AS "id!",
    NULL::integer AS character,
    p.bangboo,
    p.w_engine,
    p.timestamp AS "timestamp!",
    p.official AS "official!",
    COALESCE(bangboo_info.name, w_engine_info.name) AS name,
    COALESCE(bangboo_info.rarity, w_engine_info.rarity) AS rarity
FROM
    zzz_signals_bangboo AS l
    CROSS JOIN LATERAL unnest(l.ids, l.bangboos, l.w_engines, l.timestamps, l.officials) AS p (id, bangboo, w_engine, timestamp, official)
    LEFT JOIN bangboo_info ON bangboo_info.id = p.bangboo
    LEFT JOIN w_engine_info ON w_engine_info.id = p.w_engine
WHERE
    l.uid = $1
ORDER BY
    p.id;
