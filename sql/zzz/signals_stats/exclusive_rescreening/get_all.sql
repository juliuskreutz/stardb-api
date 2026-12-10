-- Every stats row is kept; only a missing history count is optional.
SELECT
    stats.uid AS "uid!",
    stats.luck_a AS "luck_a!",
    stats.luck_s AS "luck_s!",
    signals.pull_count::bigint AS "signal_count?"
FROM
    zzz_signals_stats_exclusive_rescreening AS stats
    LEFT JOIN zzz_signals_exclusive_rescreening AS signals USING (uid);
