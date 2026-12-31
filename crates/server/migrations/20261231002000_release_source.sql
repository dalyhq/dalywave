-- Откуда выпуск: `server` — положил конвейер по токену, `github` — сервер сам взял из выпуска проекта.
-- Своё сервер не трогает, а взятое с GitHub убирает, когда вышла версия новее или выпуск отозвали.
ALTER TABLE app_releases
    ADD COLUMN source text NOT NULL DEFAULT 'server' CHECK (source IN ('server', 'github'));
