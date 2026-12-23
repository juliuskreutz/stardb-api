-- Scores were stamped in each region's local time, so ties between regions favoured NA.
UPDATE
    scores_achievement s
SET
    timestamp = s.timestamp - CASE m.region
    WHEN 'na' THEN
        interval '-5 hours'
    WHEN 'eu' THEN
        interval '1 hour'
    ELSE
        interval '8 hours'
    END
FROM
    mihomo m
WHERE
    m.uid = s.uid;
