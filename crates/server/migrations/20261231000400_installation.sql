-- Случайный номер установки: разработчики отличают серверы в сообщениях о проблемах, не зная, чьи они.
-- Адрес говорит, чей это сервер, поэтому уходит только с согласия администратора
ALTER TABLE server_settings
    ADD COLUMN installation uuid NOT NULL DEFAULT gen_random_uuid(),
    ADD COLUMN address_to_developers boolean NOT NULL DEFAULT false;
