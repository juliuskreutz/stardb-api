-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            characters.id,
            characters.rarity,
            characters_text.name
        FROM
            characters
            LEFT JOIN characters_text ON characters_text.id = characters.id
                AND characters_text.language = $2
),
light_cone_info AS MATERIALIZED (
        SELECT
            light_cones.id,
            light_cones.rarity,
            light_cones_text.name
        FROM
            light_cones
            LEFT JOIN light_cones_text ON light_cones_text.id = light_cones.id
                AND light_cones_text.language = $2
)
SELECT
    p.id AS "id!",
    p.character,
    p.light_cone,
    p.timestamp AS "timestamp!",
    p.official AS "official!",
    COALESCE(character_info.name, light_cone_info.name) AS name,
    COALESCE(character_info.rarity, light_cone_info.rarity) AS rarity
FROM
    warps_collab_lc AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.light_cones, l.timestamps, l.officials) AS p (id, character, light_cone, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN light_cone_info ON light_cone_info.id = p.light_cone
WHERE
    l.uid = $1
ORDER BY
    p.id;
