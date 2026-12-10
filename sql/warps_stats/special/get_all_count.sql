SELECT
    stats.uid,
    stats.luck_4,
    stats.luck_5,
    warps.pull_count::bigint AS "warp_count?"
FROM
    warps_stats_special AS stats
    JOIN warps_special AS warps ON stats.uid = warps.uid
WHERE
    warps.pull_count >= 100;
