UPDATE
    warps_departure AS l
SET
    (ids, characters, light_cones, timestamps, officials) = (
    SELECT
        COALESCE(array_agg(p.id ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.character ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.light_cone ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.timestamp ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.official ORDER BY p.id), '{}')
    FROM
        unnest(l.ids, l.characters, l.light_cones, l.timestamps, l.officials) AS p (id, character, light_cone, timestamp, official)
    WHERE
        p.official)
WHERE
    l.uid = $1
    AND NOT (TRUE = ALL (l.officials));
