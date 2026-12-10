WITH threshholded_zzz_users_achievements AS (
    SELECT
        ids
    FROM
        zzz_users_achievements_completed
    WHERE
        completed_count >= GREATEST($1::bigint, 1)
),
zzz_achievements_percent AS (
    SELECT
        id,
        COUNT(*)::float / (
            SELECT
                COUNT(*)
            FROM
                threshholded_zzz_users_achievements) percent
    FROM
        threshholded_zzz_users_achievements
        CROSS JOIN LATERAL unnest(ids) AS id
    GROUP BY
        id)
INSERT INTO zzz_achievements_percent (id, percent)
SELECT
    zzz_achievements.id,
    COALESCE(percent, 0)
FROM
    zzz_achievements
    LEFT JOIN zzz_achievements_percent ON zzz_achievements.id = zzz_achievements_percent.id
ON CONFLICT (id)
    DO UPDATE SET
        percent = EXCLUDED.percent;
