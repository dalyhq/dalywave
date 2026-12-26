-- Копия базы (pg_dump) восстанавливается целиком и на новом сервере Postgres.

-- pg_dump восстанавливает с пустым search_path, а sound_key звала search_latin без схемы: столбцы
-- «sound» не считались, и артисты, альбомы и треки не загружались вовсе
ALTER FUNCTION sound_key(text) SET search_path = public;

-- Строки синхронизации помнят id транзакции (txid), а у нового сервера Postgres свой счёт, обычно
-- намного меньше: строки из копии выглядели бы «из будущего» и приходили приложениям в каждом проходе.
-- Такие строки получают номера этого сервера. Зовётся при запуске; обычно не находит ничего.
CREATE FUNCTION renumber_restored() RETURNS bigint LANGUAGE plpgsql SET search_path = public AS $$
DECLARE
    tbl   text;
    ahead boolean;
    n     bigint;
    total bigint := 0;
BEGIN
    -- API и воркер запускаются вместе
    PERFORM pg_advisory_xact_lock(hashtext('renumber_restored'));
    FOR tbl IN
        SELECT c.relname FROM pg_class c JOIN pg_attribute a ON a.attrelid = c.oid
        WHERE c.relnamespace = 'public'::regnamespace AND c.relkind = 'r'
          AND a.attname = 'txid' AND a.atttypid = 'xid8'::regtype AND NOT a.attisdropped
        ORDER BY c.relname
    LOOP
        EXECUTE format('SELECT EXISTS (SELECT FROM %I WHERE txid >= pg_snapshot_xmax(pg_current_snapshot()))', tbl)
            INTO ahead;
        CONTINUE WHEN NOT ahead;
        -- Приложения могли получить номера, которых в копии ещё не было: новые должны быть больше
        IF total = 0 THEN
            PERFORM setval('sync_rev', nextval('sync_rev') + 1000000);
        END IF;
        EXECUTE format('UPDATE %I SET rev = nextval(''sync_rev''), txid = pg_current_xact_id()
                        WHERE txid >= pg_snapshot_xmax(pg_current_snapshot())', tbl);
        GET DIAGNOSTICS n = ROW_COUNT;
        total := total + n;
    END LOOP;
    RETURN total;
END $$;
