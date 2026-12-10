SELECT
    min(p.timestamp) AS "timestamp?"
FROM
    zzz_signals_standard AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
