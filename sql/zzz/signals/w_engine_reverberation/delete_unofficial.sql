UPDATE
    zzz_signals_w_engine_reverberation AS l
SET
    (ids, characters, w_engines, timestamps, officials) = (
    SELECT
        COALESCE(array_agg(p.id ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.character ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.w_engine ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.timestamp ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.official ORDER BY p.id), '{}')
    FROM
        unnest(l.ids, l.characters, l.w_engines, l.timestamps, l.officials) AS p (id, character, w_engine, timestamp, official)
    WHERE
        p.official)
WHERE
    l.uid = $1
    AND NOT (TRUE = ALL (l.officials));
