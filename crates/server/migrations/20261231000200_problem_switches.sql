-- Отправку сообщений о проблемах разработчикам выключают двое: человек себе и администратор — всем.
-- Сообщение тогда остаётся администратору
ALTER TABLE user_settings
    ADD COLUMN share_problems boolean NOT NULL DEFAULT true;
ALTER TABLE server_settings
    ADD COLUMN problems_to_developers boolean NOT NULL DEFAULT true;
