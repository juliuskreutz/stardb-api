WITH threshholded_users_achievements AS (
    SELECT
        ids
    FROM
        users_achievements_completed
    WHERE
        completed_count >= GREATEST($1::bigint, 1)
),
achievements_percent AS (
    SELECT
        id,
        COUNT(*)::float / (
            SELECT
                COUNT(*)
            FROM
                threshholded_users_achievements) percent
    FROM
        threshholded_users_achievements
        CROSS JOIN LATERAL unnest(ids) AS id
    GROUP BY
        id)
INSERT INTO achievements_percent (id, percent)
SELECT
    achievements.id,
    COALESCE(percent, 0)
FROM
    achievements
    LEFT JOIN achievements_percent ON achievements.id = achievements_percent.id
ON CONFLICT (id)
    DO UPDATE SET
        percent = EXCLUDED.percent;
