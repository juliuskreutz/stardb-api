UPDATE
    gi_wishes_chronicled AS l
SET
    (ids, characters, weapons, timestamps, officials) = (
    SELECT
        COALESCE(array_agg(p.id ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.character ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.weapon ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.timestamp ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.official ORDER BY p.id), '{}')
    FROM
        unnest(l.ids, l.characters, l.weapons, l.timestamps, l.officials) AS p (id, character, weapon, timestamp, official)
    WHERE
        p.official)
WHERE
    l.uid = $1
    AND NOT (TRUE = ALL (l.officials));
