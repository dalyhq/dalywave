# DalyWave в одному контейнері

Англійською: [all-in-one.md](all-in-one.md)

`ghcr.io/dalyhq/all-in-one` — один контейнер, у якому є все потрібне: API з сайтом, фоновий воркер,
PostgreSQL і щоденні копії бази. Він зручний для NAS або домашнього сервера, де застосунки додають по
одному контейнеру: Unraid, CasaOS, Synology, звичайний `docker run`.

Беріть [Docker Compose](install.uk.md), якщо він вам звичний, одразу потрібні аналіз звуку чи
завантажувач або база згодом переїде на іншу машину. [Перейти пізніше](#перенесення-між-ними) можна без
втрат.

## Запуск

```sh
docker run -d --name dalywave --restart unless-stopped \
  -p 8400:8400 \
  -e DALYWAVE_PUBLIC_URL=http://192.168.1.20:8400 \
  -v dalywave:/data \
  -v /srv/music:/music:ro \
  ghcr.io/dalyhq/all-in-one:latest
```

Замініть адресу на ту, яку відкриватимете в браузері, точно так, як вона там виглядає, а `/srv/music` —
на свою папку з музикою: вона підключена лише для читання й ніколи не змінюється. Одразу відкрийте
адресу і створіть адміністратора; доти це може зробити будь-хто, хто дістанеться сервера.

Паролі вигадувати не треба. Під час першого запуску контейнер сам створює пароль бази й секретний ключ і
зберігає їх у `/data/secrets`. Мережевого порту в PostgreSQL немає зовсім.

| У налаштуваннях NAS | Значення |
|---|---|
| Порт | `8400` у контейнері |
| Шлях `/data` | база, обкладинки, копії треків, резервні копії. Локальний диск, не NFS і не SMB |
| Шлях `/music` | ваша папка з музикою, лише для читання |
| `DALYWAVE_PUBLIC_URL` | адреса, яку відкривають люди; без неї — `http://localhost:8400` |
| `PUID`, `PGID` | хто володіє `/data` і читає `/music`; типово `10001`, на Unraid — `99` і `100` |

Не використовуйте `--user`: задайте `PUID` і `PGID`. Решта налаштувань `DALYWAVE_*` працює, як у
[.env.example](../../infra/selfhost/.env.example): провайдери входу, каталог Deezer, сховище S3, Web
Push. HTTPS налаштовується так само, [як із Compose](install.uk.md#зворотний-проксі-та-https); він
потрібен застосункам для телефона й комп’ютера.

Якщо зупиняється база, API чи воркер, увесь контейнер завершується з помилкою, і
`--restart unless-stopped` запускає його знову. Стан видно в `docker ps`.

## Аналіз звуку

Сервісу аналізу звуку `ml` в образі немає: він великий і займає до 3 ГБ пам’яті. Музика грає й без
нього, але хвиля просто перемішує медіатеку, переходи «Діджея» й пошук за звучанням недоступні, а
**Адмінка → Здоров’я** показує, що `ml` не працює. Щоб додати його, запустіть поруч у спільній мережі:

```sh
docker network create dalywave
docker run -d --name dalywave-ml --restart unless-stopped --network dalywave \
  --cpus 2 --memory 3g -v dalywave-ml-models:/models ghcr.io/dalyhq/ml:latest
```

Потім створіть контейнер `dalywave` заново (`docker rm -f dalywave`, дані лишаються в томі) з трьома
додатковими параметрами:

```sh
  --network dalywave \
  -e DALYWAVE_ML_URL=http://dalywave-ml:8403 \
  -e DALYWAVE_STORAGE_ML_URL=http://dalywave:8400 \
```

У його моделей власна, некомерційна ліцензія: див.
[Моделі аналізу звуку](install.uk.md#моделі-аналізу-звуку).

## Оновлення

```sh
docker pull ghcr.io/dalyhq/all-in-one:latest
docker rm -f dalywave
```

Потім виконайте той самий `docker run`. Під час запуску база оновлюється, повернутися до старішої версії
вже не можна, тому спершу скопіюйте свіжу резервну копію на іншу машину.

Застосунки оновлюються без вас: протягом години сервер сам забирає нові версії для Mac, Windows і Android із
випуску на GitHub, а встановлені в людей застосунки оновлюються з нього. `DALYWAVE_APPS_REPO=off` це вимикає.

## Резервні копії

Копія бази з’являється в `/data/backups` через десять хвилин після запуску, далі — раз на добу,
зберігаються останні 14; їх показує й перевіряє **Адмінка → Резервні копії**. Копіюйте їх на іншу машину:

```sh
docker cp dalywave:/data/backups ./backups
```

Щоб повернутися до копії, зупиніть контейнер, відновіть базу й запустіть його:

```sh
docker stop dalywave
docker run --rm -v dalywave:/data ghcr.io/dalyhq/all-in-one:latest \
  restore /data/backups/dalywave-2026-12-25.sql.gz
docker start dalywave
```

Копія спершу завантажується поруч із поточною базою й замінює її, лише якщо помилок не було. Підходять і
копії попередніх версій, і копії з Compose. Для файлу поза томом додайте
`-v "$PWD/dump.sql.gz:/dump.sql.gz:ro"` і напишіть `restore /dump.sql.gz`.

У копії — медіатека, плейлисти, люди й історія прослуховувань. Обкладинки, кліпи й завантажене лежать у
`/data/files`; копіюйте і цю папку.

## Перенесення між ними

**З Compose в один контейнер.** У папці з `docker-compose.yml`:

```sh
docker compose stop api worker backup
docker compose exec -T db pg_dump -U dalywave --no-owner dalywave | gzip > dalywave.sql.gz
docker compose stop
docker run --rm -v dalywave_data:/from:ro -v dalywave:/data --entrypoint sh \
  ghcr.io/dalyhq/all-in-one:latest -c 'mkdir -p /data/files && cp -a /from/. /data/files/'
docker run --rm -v dalywave:/data -v "$PWD/dalywave.sql.gz:/dalywave.sql.gz:ro" \
  ghcr.io/dalyhq/all-in-one:latest restore /dalywave.sql.gz
```

Запустіть контейнер, як описано [вище](#запуск), і додайте `-e DALYWAVE_SECRET_KEY=…` з ключем із `.env`;
без нього всім доведеться увійти знову.

**З одного контейнера в Compose.** Підготуйте `.env`, як в [інструкції](install.uk.md#швидкий-старт), але
`DALYWAVE_SECRET_KEY` візьміть із `docker exec dalywave cat /data/secrets/secret_key`. Далі:

```sh
docker exec -u dalywave dalywave bash -c \
  'PGPASSWORD=$(cat /data/secrets/db_password) pg_dump -h /run/postgresql -U dalywave --no-owner dalywave' \
  | gzip > dalywave.sql.gz
docker stop dalywave
docker compose create
docker run --rm -v dalywave:/from:ro -v dalywave_data:/data --entrypoint sh \
  ghcr.io/dalyhq/all-in-one:latest -c 'cp -a /from/files/. /data/'
docker compose up -d --wait db
gunzip -c dalywave.sql.gz | docker compose exec -T db psql -q -v ON_ERROR_STOP=1 -U dalywave -d dalywave
docker compose up -d
```

Не видаляйте старі томи, доки не перевірите нове встановлення.
