-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            gi_characters
),
weapon_info AS MATERIALIZED (
        SELECT
            id,
            rarity
        FROM
            gi_weapons
)
SELECT
    p.character,
    p.weapon,
    COALESCE(character_info.rarity, weapon_info.rarity) AS rarity,
    p.timestamp AS "timestamp!"
FROM
    gi_wishes_chronicled AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.weapons, l.timestamps, l.officials) AS p (id, character, weapon, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN weapon_info ON weapon_info.id = p.weapon
WHERE
    l.uid = $1
ORDER BY
    p.id;
