-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            characters
),
light_cone_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            light_cones
)
SELECT
    p.character,
    p.light_cone,
    COALESCE(character_info.rarity, light_cone_info.rarity) AS rarity,
    p.timestamp AS "timestamp!"
FROM
    warps_collab_lc AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.light_cones, l.timestamps, l.officials) AS p (id, character, light_cone, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN light_cone_info ON light_cone_info.id = p.light_cone
WHERE
    l.uid = $1
ORDER BY
    p.id;
