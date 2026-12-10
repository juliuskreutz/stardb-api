SELECT
    max(p.timestamp)
FROM
    gi_wishes_character AS l
    CROSS JOIN LATERAL unnest(l.timestamps) AS p (timestamp)
WHERE
    l.uid = $1;
