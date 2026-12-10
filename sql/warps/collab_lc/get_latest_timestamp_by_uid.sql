SELECT
    max(p.timestamp)
FROM
    warps_collab_lc AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
