-- Что помогает найти причину: последние шаги (виды экранов и отказы сервера, без названий) и снимок,
-- если человек его приложил. Об ошибках программы человек не просил сообщать: их отправку включает администратор
ALTER TABLE problems
    ADD COLUMN trail jsonb NOT NULL DEFAULT '[]',
    ADD COLUMN shot  bytea;
ALTER TABLE server_settings
    ADD COLUMN errors_to_developers boolean NOT NULL DEFAULT false;
