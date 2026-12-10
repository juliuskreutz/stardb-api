-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            zzz_characters.id,
            zzz_characters.rarity,
            zzz_characters_text.name
        FROM
            zzz_characters
            LEFT JOIN zzz_characters_text ON zzz_characters_text.id = zzz_characters.id
                AND zzz_characters_text.language = $2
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
    p.character,
    NULL::integer AS bangboo,
    p.w_engine,
    p.timestamp AS "timestamp!",
    p.official AS "official!",
    COALESCE(character_info.name, w_engine_info.name) AS name,
    COALESCE(character_info.rarity, w_engine_info.rarity) AS rarity
FROM
    zzz_signals_w_engine_reverberation AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.w_engines, l.timestamps, l.officials) AS p (id, character, w_engine, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN w_engine_info ON w_engine_info.id = p.w_engine
WHERE
    l.uid = $1
ORDER BY
    p.id;
