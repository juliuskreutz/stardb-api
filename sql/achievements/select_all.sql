INSERT INTO users_achievements_completed AS t (username, ids)
    VALUES ($1, ARRAY (
            SELECT
                id
            FROM
                achievements
            WHERE
                SET IS NULL
                AND NOT impossible
            ORDER BY
                id))
ON CONFLICT (username)
    DO UPDATE SET
        ids = ARRAY (
            SELECT
                unnest(t.ids)
            UNION
            SELECT
                unnest(EXCLUDED.ids)
            ORDER BY
                1);
