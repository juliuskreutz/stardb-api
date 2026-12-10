-- unnest() of a column is estimated at 10 rows, which makes plain catalog joins do
-- one index lookup per pull; materialized catalogs are hash joined instead.
WITH character_info AS MATERIALIZED (
        SELECT
            gi_characters.id,
            gi_characters.rarity,
            gi_characters_text.name
        FROM
            gi_characters
            LEFT JOIN gi_characters_text ON gi_characters_text.id = gi_characters.id
                AND gi_characters_text.language = $2
),
weapon_info AS MATERIALIZED (
        SELECT
            gi_weapons.id,
            gi_weapons.rarity,
            gi_weapons_text.name
        FROM
            gi_weapons
            LEFT JOIN gi_weapons_text ON gi_weapons_text.id = gi_weapons.id
                AND gi_weapons_text.language = $2
)
SELECT
    p.id AS "id!",
    p.character,
    p.weapon,
    p.timestamp AS "timestamp!",
    p.official AS "official!",
    COALESCE(character_info.name, weapon_info.name) AS name,
    COALESCE(character_info.rarity, weapon_info.rarity) AS rarity
FROM
    gi_wishes_chronicled AS l
    CROSS JOIN LATERAL unnest(l.ids, l.characters, l.weapons, l.timestamps, l.officials) AS p (id, character, weapon, timestamp, official)
    LEFT JOIN character_info ON character_info.id = p.character
    LEFT JOIN weapon_info ON weapon_info.id = p.weapon
WHERE
    l.uid = $1
ORDER BY
    p.id;
