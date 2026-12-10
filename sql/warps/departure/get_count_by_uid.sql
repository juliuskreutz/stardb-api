SELECT
    COALESCE((
        SELECT
            pull_count
        FROM
            warps_departure
        WHERE
            uid = $1), 0)::bigint AS "count?";
