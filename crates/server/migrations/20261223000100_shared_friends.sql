-- Общий список друзей у провайдера входа (daly.rest): главный — он, здесь его отражение.
--
-- `shared_at` — с какого момента о строке знает провайдер: пропала у него — пропадёт здесь. NULL — знаем
-- только мы (прежняя дружба, вход без провайдера, провайдер молчал): такие строки ждут отправки и сами
-- не исчезают. Ответ провайдера, спрошенный раньше этого момента, строку не отменяет.
--
-- Все нынешние дружбы, запросы и отказы получают NULL: их перенесёт первая же сверка, повторять её можно
-- сколько угодно.

ALTER TABLE friendships ADD COLUMN shared_at timestamptz;

ALTER TABLE friend_requests
    ADD COLUMN shared_at timestamptz,
    -- Получателю уже сказали. Прежние запросы — да; пришедшие от провайдера — после его же сверки
    ADD COLUMN told boolean NOT NULL DEFAULT true;

-- Человек разрешил показывать нам друзей (scope `friends`): узнаём по ответу провайдера
ALTER TABLE user_identities ADD COLUMN friends_granted boolean NOT NULL DEFAULT false;

-- Человек убрал друга, отклонил или отозвал запрос. Здесь это действует сразу, а провайдеру уходит, когда он
-- ответит: до тех пор его прежний ответ дружбу не возвращает.
CREATE TABLE friend_removals (
    user_id      uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    other_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    removed_at   timestamptz NOT NULL DEFAULT clock_timestamp(),
    delivered_at timestamptz,
    PRIMARY KEY (user_id, other_id),
    CHECK (user_id <> other_id)
);
CREATE INDEX friend_removals_other ON friend_removals (other_id);

-- Друзья и запросы из общего списка, которых в DalyWave нет: список целиком повторяет ответ провайдера
CREATE TABLE outside_friends (
    id         uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    subject    text        NOT NULL,
    name       text        NOT NULL,
    avatar_url text,
    relation   text        NOT NULL CHECK (relation IN ('friend', 'incoming', 'outgoing')),
    since      timestamptz NOT NULL,
    UNIQUE (user_id, subject)
);
