-- DalyHub: подключение по коду, переезд людей на его вход и общая приватная сессия.

-- Одна строка: у сервера один Хаб. Заданный в окружении (DALYWAVE_HUB_*) главнее и сюда не пишется
CREATE TABLE hub (
    one              boolean PRIMARY KEY DEFAULT true CHECK (one),
    url              text        NOT NULL,          -- адрес для людей
    base             text        NOT NULL,          -- адрес для сервера: соседний контейнер, домашняя сеть
    name             text        NOT NULL,          -- как хозяин назвал дом
    service_id       uuid        NOT NULL,
    issuer           text        NOT NULL,
    client_id        text        NOT NULL,
    client_secret    bytea       NOT NULL,          -- зашифрован ключом из SECRET_KEY (crypto::seal)
    friends_endpoint text        NOT NULL,
    token            bytea       NOT NULL,          -- токен моста, зашифрован так же
    address          text        NOT NULL,          -- наш публичный адрес, названный при подключении
    paired_at        timestamptz NOT NULL DEFAULT now()
);

-- Кого перевели на вход через Хаб: вернуть можно ровно тех же и ровно то же
CREATE TABLE hub_moves (
    user_id     uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    from_issuer text        NOT NULL,
    subject     text        NOT NULL,
    to_issuer   text        NOT NULL,
    main        boolean     NOT NULL,               -- это был основной вход: users.issuer
    admin       boolean     NOT NULL,               -- этот центр выдал admin: users.idp_admin_issuer
    joined      boolean     NOT NULL,               -- вход через Хаб у человека уже был: прежний просто убран
    moved_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, from_issuer, subject)
);

-- Что о приватной сессии человека знают обе стороны: разница с private_sessions — то, чего Хаб ещё не слышал
CREATE TABLE hub_private (
    user_id uuid    PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    agreed  boolean NOT NULL
);
