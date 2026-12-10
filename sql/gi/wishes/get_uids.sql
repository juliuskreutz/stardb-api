SELECT
    uid
FROM
    gi_profiles
WHERE
    EXISTS (
        SELECT
            *
        FROM (
            SELECT
                uid
            FROM
                gi_wishes_beginner WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                gi_wishes_standard WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                gi_wishes_character WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                gi_wishes_weapon WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                gi_wishes_chronicled WHERE pull_count > 0) gi_wishes
        WHERE
            gi_profiles.uid = gi_wishes.uid)
    AND NOT EXISTS (
        SELECT
            *
        FROM
            gi_connections
        WHERE
            gi_profiles.uid = gi_connections.uid
            AND gi_connections.private);
