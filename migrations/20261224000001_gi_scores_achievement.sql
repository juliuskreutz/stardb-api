-- Genshin players on the achievement leaderboard, like scores_achievement and mihomo for HSR.
CREATE TABLE gi_scores_achievement (
    uid integer PRIMARY KEY REFERENCES gi_profiles (uid) ON UPDATE CASCADE ON DELETE CASCADE,
    region text NOT NULL,
    level integer NOT NULL,
    signature text NOT NULL,
    avatar_icon text NOT NULL,
    achievement_count integer NOT NULL,
    timestamp timestamptz NOT NULL,
    updated_at timestamptz NOT NULL
);
