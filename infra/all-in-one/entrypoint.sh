#!/bin/bash
# Образ «всё в одном»: Postgres, API с сайтом, воркер и ежедневные копии базы под одним присмотром.
# Умер любой из процессов — останавливаются все и контейнер завершается с ошибкой: дальше его
# поднимет --restart. Команды: serve (по умолчанию) и restore <копия.sql.gz>.
#
# Всё лежит в /data:
#   postgres/18 — база, files — обложки и копии треков, backups — дампы, secrets — ключ и пароль базы
set -euo pipefail

DATA=/data
PGDATA=$DATA/postgres/18
SECRETS=$DATA/secrets
BACKUPS=$DATA/backups
SOCKETS=/run/postgresql
export PATH=/usr/lib/postgresql/18/bin:$PATH

say() { echo "dalywave: $*" >&2; }
die() { say "$*"; exit 1; }

# ─── От root: права на том, дальше — обычный пользователь ───
if [ "$(id -u)" = 0 ]; then
  uid=${PUID:-10001} gid=${PGID:-$(id -g dalywave)}
  [[ $uid =~ ^[1-9][0-9]*$ && $gid =~ ^[1-9][0-9]*$ ]] || die "PUID and PGID must be non-zero numbers"
  groupmod -o -g "$gid" dalywave
  usermod -o -u "$uid" -g "$gid" dalywave >/dev/null
  mkdir -p "$DATA" "$SOCKETS"
  chown "$uid:$gid" "$SOCKETS"
  # Весь том перебираем, только когда сменился владелец (новый том, другой PUID)
  if [ "$(stat -c %u:%g "$DATA")" != "$uid:$gid" ] || [ -n "$(find "$DATA" -maxdepth 3 ! -user "$uid" -print -quit)" ]; then
    chown -R "$uid:$gid" "$DATA" || die "cannot change the owner of /data to $uid:$gid"
  fi
  exec setpriv --reuid="$uid" --regid="$gid" --init-groups --inh-caps=-all --bounding-set=-all --no-new-privs "$0" "$@"
fi
[ "$(id -un 2>/dev/null)" = dalywave ] || die "do not use --user; set PUID and PGID instead"

mountpoint -q "$DATA" || say "WARNING: no volume is mounted at /data — everything is lost when this container is removed"

# Один том — один контейнер: две базы на одних файлах их испортят. Замок держат и дети процесса,
# поэтому он свободен, только когда прежний Postgres точно завершился
exec 9>"$DATA/.lock"
flock -n 9 || die "/data is already in use by another container"

umask 077
mkdir -p "$DATA/postgres" "$DATA/files" "$SECRETS" "$BACKUPS"

# Секрет создаётся один раз; через временный файл, чтобы обрыв не оставил пустой
secret() {
  [ -s "$SECRETS/$1" ] || { openssl rand -hex "$2" > "$SECRETS/$1.new"; mv "$SECRETS/$1.new" "$SECRETS/$1"; }
}
secret db_password 24
if [ -z "${DALYWAVE_SECRET_KEY:-}" ]; then
  secret secret_key 32
  DALYWAVE_SECRET_KEY=$(<"$SECRETS/secret_key")
fi

# ─── Postgres: только сокет внутри контейнера, без сетевого порта ───
if [ ! -s "$PGDATA/PG_VERSION" ]; then
  [ -z "$(ls -A "$DATA/postgres")" ] || [ -d "$PGDATA.new" ] || die "/data/postgres holds a database of another major version"
  say "creating the database"
  rm -rf "$PGDATA.new"
  initdb -D "$PGDATA.new" -U dalywave --pwfile="$SECRETS/db_password" --auth=scram-sha-256 \
    --encoding=UTF8 --locale=en_US.UTF-8 >/dev/null
  sync
  mv "$PGDATA.new" "$PGDATA"
fi
# Замок выше наш, значит прежний Postgres мёртв, а его номер процесса мог достаться другому
rm -f "$PGDATA/postmaster.pid" "$SOCKETS"/.s.PGSQL.*

export PGHOST=$SOCKETS PGUSER=dalywave PGDATABASE=dalywave
PGPASSWORD=$(<"$SECRETS/db_password")
export PGPASSWORD
postgres=''
start_postgres() {
  # Общая память файлами в базе: у docker run /dev/shm всего 64 МБ, больших запросов он не выдержал бы.
  # Без DALYWAVE_*: базе настройки сервера ни к чему
  env -u PGPASSWORD -u DALYWAVE_SECRET_KEY postgres -D "$PGDATA" -c listen_addresses= -c unix_socket_directories="$SOCKETS" \
    -c unix_socket_permissions=0700 -c dynamic_shared_memory_type=mmap &
  postgres=$!
  # После сбоя база сначала доигрывает журнал
  until pg_isready -q -d postgres; do
    kill -0 "$postgres" 2>/dev/null || die "the database did not start"
    sleep 0.3
  done
}
stop_postgres() {
  [ -n "$postgres" ] && kill -0 "$postgres" 2>/dev/null || return 0
  # INT — быстрая остановка: соединения рвутся, данные сбрасываются на диск
  kill -INT "$postgres"
  wait "$postgres" || true
}
has_db() { [ "$(psql -d postgres -Atc "SELECT 1 FROM pg_database WHERE datname = '$1'")" = 1 ]; }

# ─── restore: копия вместо нынешней базы ───
if [ "${1:-serve}" = restore ]; then
  file=${2:-}
  [ -r "$file" ] || die "usage: restore /data/backups/dalywave-YYYY-MM-DD.sql.gz"
  gzip -t "$file" || die "$file is damaged"
  trap stop_postgres EXIT
  start_postgres
  # В соседнюю базу: нынешняя остаётся целой, пока копия не легла без ошибок
  dropdb --if-exists dalywave_restore
  createdb dalywave_restore
  # sed — для копий, снятых до 0.2.0: без него пропали бы артисты, альбомы и треки
  gunzip -c "$file" \
    | sed "s/^SELECT pg_catalog.set_config('search_path', '', false);/SET search_path = public;/" \
    | psql -q -v ON_ERROR_STOP=1 -d dalywave_restore >/dev/null \
    || die "restore failed, the current database is unchanged"
  [ "$(psql -d dalywave_restore -Atc "SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")" = t ] \
    || die "$file is not a DalyWave backup, the current database is unchanged"
  dropdb --if-exists dalywave
  psql -q -d postgres -c 'ALTER DATABASE dalywave_restore RENAME TO dalywave'
  say "restored from $file"
  exit 0
fi
[ "${1:-serve}" = serve ] || exec "$@"

# ─── serve ───
api='' worker='' backup=''
stopping=''
trap 'stopping=1' TERM INT

start_postgres
has_db dalywave || createdb dalywave

export DALYWAVE_SECRET_KEY
export DALYWAVE_DATABASE_URL="postgres://dalywave:$PGPASSWORD@localhost/dalywave?host=$SOCKETS"
export DALYWAVE_STORAGE_PATH=$DATA/files DALYWAVE_BACKUP_DIR=$BACKUPS

env -u PGPASSWORD dalywave-api &
api=$!
env -u PGPASSWORD dalywave-worker &
worker=$!

# Как контейнер backup в infra/selfhost: копия раз в сутки, хранятся последние 14. Первая ждёт
# миграций, чтобы не снять пустую базу
(
  trap - TERM INT
  sleep 600 & wait $!
  while true; do
    f=$BACKUPS/dalywave-$(date +%F).sql.gz
    if (set -o pipefail; pg_dump --no-owner | gzip > "$f.tmp"); then mv "$f.tmp" "$f"; else rm -f "$f.tmp"; say "pg_dump failed"; fi
    find "$BACKUPS" -name 'dalywave-*.sql.gz' -mtime +13 -delete
    sleep 86400 & wait $!
  done
) &
backup=$!

code=0
if [ -z "$stopping" ]; then
  # Возвращается, когда умер любой из процессов или пришёл сигнал остановки
  wait -n "$postgres" "$api" "$worker" "$backup" || true
fi
if [ -z "$stopping" ]; then
  code=1
  for p in postgres api worker backup; do
    kill -0 "${!p}" 2>/dev/null || say "$p has stopped, shutting down"
  done
fi

# docker stop ждёт 10 секунд: серверу и воркеру — до 5, остальное — чистому завершению базы.
# Прерванную задачу воркер возьмёт заново
kill "$api" "$worker" "$backup" 2>/dev/null || true
for _ in $(seq 25); do
  kill -0 "$api" 2>/dev/null || kill -0 "$worker" 2>/dev/null || break
  sleep 0.2
done
kill -KILL "$api" "$worker" 2>/dev/null || true
stop_postgres
exit "$code"
