SELECT
    min(p.timestamp) AS "timestamp?"
FROM
    zzz_signals_bangboo AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
