INSERT INTO zzz_uids (uid, name)
    VALUES ($1, $2)
ON CONFLICT (uid)
    DO UPDATE SET
        name = EXCLUDED.name
    WHERE
        EXCLUDED.name <> '';

