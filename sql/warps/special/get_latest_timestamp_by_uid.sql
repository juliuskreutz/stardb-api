SELECT
    max(p.timestamp)
FROM
    warps_special AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
