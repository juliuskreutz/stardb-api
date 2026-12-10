SELECT
    stats.uid,
    stats.luck_4,
    stats.luck_5,
    wishes.pull_count::bigint AS "wish_count?"
FROM
    gi_wishes_stats_chronicled AS stats
    JOIN gi_wishes_chronicled AS wishes USING (uid)
WHERE
    wishes.pull_count >= 100;
