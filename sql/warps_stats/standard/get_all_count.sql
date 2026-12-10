SELECT
    stats.uid,
    stats.luck_4,
    stats.luck_5,
    warps.pull_count::bigint AS "warp_count?"
FROM
    warps_stats_standard AS stats
    JOIN warps_standard AS warps ON stats.uid = warps.uid
WHERE
    warps.pull_count >= 100;
