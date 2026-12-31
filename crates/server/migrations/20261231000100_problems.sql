-- Сообщения людей о том, что в программе что-то не работает. Разработчикам уходит только `outgoing` —
-- текст без личного (crates/server/src/problems.rs)
CREATE TABLE problems (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    text        text        NOT NULL,             -- как написал человек: видит только администратор
    outgoing    text        NOT NULL,
    screen      text,                             -- вид экрана, а не адрес: в адресе бывает название
    platform    text        NOT NULL,
    app         text        NOT NULL,
    system      text,
    server      text        NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    send_at     timestamptz,                      -- NULL — отправлять не нужно, уже ушло или больше не пробуем
    tries       integer     NOT NULL DEFAULT 0,
    sent_at     timestamptz,
    resolved_at timestamptz,
    resolved_by uuid        REFERENCES users (id) ON DELETE SET NULL
);
CREATE INDEX problems_send ON problems (send_at) WHERE send_at IS NOT NULL;
CREATE INDEX problems_open ON problems (created_at DESC) WHERE resolved_at IS NULL;
CREATE INDEX problems_user ON problems (user_id);
