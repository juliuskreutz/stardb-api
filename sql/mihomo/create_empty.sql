INSERT INTO mihomo (uid, region, name, level, signature, avatar_icon, achievement_count, updated_at)
    VALUES ($1, $2, '', 0, '', '', 0, to_timestamp(0))
ON CONFLICT (uid)
    DO NOTHING;

