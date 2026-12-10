-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            zzz_characters
),
w_engine_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            zzz_w_engines
)
SELECT
    p.character,
    NULL::integer AS bangboo,
    p.w_engine,
    COALESCE(character_info.rarity, w_engine_info.rarity) AS rarity,
    p.timestamp AS "timestamp!"
FROM
    zzz_signals_w_engine_reverberation AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.w_engines, l.timestamps, l.officials) AS p (id, character, w_engine, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN w_engine_info ON w_engine_info.id = p.w_engine
WHERE
    l.uid = $1
ORDER BY
    p.id;
