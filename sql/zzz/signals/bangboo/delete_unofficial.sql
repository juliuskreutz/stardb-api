UPDATE
    zzz_signals_bangboo AS l
SET
    (ids, bangboos, w_engines, timestamps, officials) = (
    SELECT
        COALESCE(array_agg(p.id ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.bangboo ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.w_engine ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.timestamp ORDER BY p.id), '{}'),
        COALESCE(array_agg(p.official ORDER BY p.id), '{}')
    FROM
        unnest(l.ids, l.bangboos, l.w_engines, l.timestamps, l.officials) AS p (id, bangboo, w_engine, timestamp, official)
    WHERE
        p.official)
WHERE
    l.uid = $1
    AND NOT (TRUE = ALL (l.officials));
