SELECT
    uid
FROM
    zzz_uids
WHERE
    EXISTS (
        SELECT
            *
        FROM (
            SELECT
                uid
            FROM
                zzz_signals_standard WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                zzz_signals_special WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                zzz_signals_w_engine WHERE pull_count > 0
            UNION ALL
            SELECT
                uid
            FROM
                zzz_signals_bangboo WHERE pull_count > 0
            UNION ALL
            SELECT uid FROM zzz_signals_exclusive_rescreening WHERE pull_count > 0
            UNION ALL
            SELECT uid FROM zzz_signals_w_engine_reverberation WHERE pull_count > 0) zzz_signals
        WHERE
            zzz_uids.uid = zzz_signals.uid)
    AND NOT EXISTS (
        SELECT
            *
        FROM
            zzz_connections
        WHERE
            zzz_uids.uid = zzz_connections.uid
            AND zzz_connections.private);
