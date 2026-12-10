SELECT
    uid
FROM
    mihomo
WHERE
    EXISTS (
        SELECT
            *
        FROM (
            SELECT
                uid
            FROM
                warps_departure WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                warps_standard WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                warps_special WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                warps_lc WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                warps_collab WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                warps_collab_lc WHERE pull_count > 0) warps
        WHERE
            mihomo.uid = warps.uid)
    AND NOT EXISTS (
        SELECT
            *
        FROM
            connections
        WHERE
            mihomo.uid = connections.uid
            AND connections.private);
