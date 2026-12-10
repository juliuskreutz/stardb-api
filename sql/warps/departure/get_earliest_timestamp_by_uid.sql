SELECT
    min(p.timestamp)
FROM
    warps_departure AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
