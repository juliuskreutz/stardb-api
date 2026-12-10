SELECT
    username,
    unnest(ids) AS "id!"
FROM
    gi_users_achievements_completed
WHERE
    username = $1;
