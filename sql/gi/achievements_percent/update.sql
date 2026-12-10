WITH threshholded_gi_users_achievements AS (
    SELECT
        ids
    FROM
        gi_users_achievements_completed
    WHERE
        completed_count >= GREATEST($1::bigint, 1)
),
gi_achievements_percent AS (
    SELECT
        id,
        COUNT(*)::float / (
            SELECT
                COUNT(*)
            FROM
                threshholded_gi_users_achievements) percent
    FROM
        threshholded_gi_users_achievements
        CROSS JOIN LATERAL unnest(ids) AS id
    GROUP BY
        id)
INSERT INTO gi_achievements_percent (id, percent)
SELECT
    gi_achievements.id,
    COALESCE(percent, 0)
FROM
    gi_achievements
    LEFT JOIN gi_achievements_percent ON gi_achievements.id = gi_achievements_percent.id
ON CONFLICT (id)
    DO UPDATE SET
        percent = EXCLUDED.percent;
