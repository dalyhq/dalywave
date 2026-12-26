#!/usr/bin/env bash
# Стенд для нативных приложений: свой сервер на :8410 с вымышленной музыкой и людьми.
#
#   tools/native/stand.sh up      поднять (первый раз — собрать музыку, базу и наполнить)
#   tools/native/stand.sh down    остановить; данные остаются
#   tools/native/stand.sh token   токен приложения владельца: DALYWAVE_DEV_TOKEN для симулятора
#
# STAND=store — вторая библиотека для снимков App Store (:8411): обложки и музыка из tools/native/store.
#
# Не пересекается с `make api`: своя база (контейнер dalywave-native-pg, :5460), свои файлы (target/native-stand).
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
dir="$root/target/native-stand" port=8410 db=dalywave name="Стенд DalyWave" lib=()
[ "${STAND:-}" = store ] && dir="$root/target/native-store" port=8411 db=dalywave_store name=DalyWave lib=("$root/tools/native/store/albums.json" "$root/target/native-store/covers")
pg=dalywave-native-pg
api=http://localhost:$port
mkdir -p "$dir/files"

env_file="$dir/env"
if [ ! -f "$env_file" ]; then
  umask 077
  cat > "$env_file" <<ENV
export DALYWAVE_DATABASE_URL=postgres://dalywave:dalywave@127.0.0.1:5460/$db
export DALYWAVE_LISTEN=0.0.0.0:$port
export DALYWAVE_PUBLIC_URL=$api
export DALYWAVE_SECRET_KEY=$(openssl rand -hex 32)
export DALYWAVE_STORAGE=fs
export DALYWAVE_STORAGE_PATH=$dir/files
export DALYWAVE_MUSIC_DIRS=$dir/music
export DALYWAVE_SERVER_NAME="$name"
export DALYWAVE_DEMO_ACCOUNT=demo
export DALYWAVE_MDNS=false
export STAND_PASSWORD=$(openssl rand -hex 12)
ENV
fi
# shellcheck disable=SC1090
source "$env_file"
# Сайт для экрана входа: `cd apps/ui && bun run build`
[ -d "$root/apps/ui/.output/public" ] && export DALYWAVE_STATIC_DIR="$root/apps/ui/.output/public"

stop() {
  for p in api worker; do
    [ -f "$dir/$p.pid" ] && kill "$(cat "$dir/$p.pid")" 2>/dev/null || true
    rm -f "$dir/$p.pid"
  done
}

case "${1:-up}" in
up)
  [ ${#lib[@]} -gt 0 ] && [ ! -d "${lib[1]}" ] && bun "$root/tools/native/store/covers.mjs" "${lib[1]}"
  python3 "$root/tools/native/music.py" "$dir/music" ${lib[@]+"${lib[@]}"}
  docker start $pg >/dev/null 2>&1 || docker run -d --name $pg \
    -e POSTGRES_USER=dalywave -e POSTGRES_PASSWORD=dalywave -e POSTGRES_DB=dalywave \
    -p 127.0.0.1:5460:5432 -v dalywave-native-pg:/var/lib/postgresql pgvector/pgvector:pg18 >/dev/null
  for _ in $(seq 1 60); do
    docker exec $pg pg_isready -h 127.0.0.1 -U dalywave -q 2>/dev/null && break
    sleep 0.5
  done
  docker exec $pg psql -U dalywave -qtc "SELECT 1 FROM pg_database WHERE datname='$db'" | grep -q 1 || docker exec $pg createdb -U dalywave "$db"
  stop
  cd "$dir"
  nohup "$root/target/debug/dalywave-api" > api.log 2>&1 & echo $! > api.pid
  for _ in $(seq 1 60); do curl -sf $api/api/healthz >/dev/null && break; sleep 0.5; done
  nohup "$root/target/debug/dalywave-worker" > worker.log 2>&1 & echo $! > worker.pid
  seed="$root/tools/native/seed.mjs"
  bun "$seed" $api "$dir" ${lib[@]+"${lib[0]}"}
  # Слова сервер ищет в LRCLIB; у вымышленных песен их там нет — кладём сразу
  words=$'Первая строка этой песни\nВторая строка чуть длиннее первой\nТретья — короче\nЗдесь начинается припев\nОн повторяется дважды\nКонец куплета'
  [ ${#lib[@]} -gt 0 ] && words="$(cat "$root/tools/native/store/words.txt")"
  docker exec -i $pg psql -U dalywave -q -v ON_ERROR_STOP=1 -v words="$words" "$db" <<'SQL'
WITH w AS (SELECT string_to_array(:'words', E'\n') AS w)
INSERT INTO track_lyrics (track_id, synced, lines, plain, source)
SELECT t.id, true, jsonb_agg(jsonb_build_object('t_ms', 8000 + 4200 * i, 'text', w.w[i % cardinality(w.w) + 1]) ORDER BY i), string_agg(w.w[i % cardinality(w.w) + 1], E'\n' ORDER BY i), 'lrclib'
FROM tracks t, w, generate_series(0, 60) i
WHERE 8000 + 4200 * i < t.duration_ms - 8000
GROUP BY t.id
ON CONFLICT (track_id) DO UPDATE SET synced = true, lines = excluded.lines, plain = excluded.plain, not_found_until = NULL;
SQL
  ;;
down) stop; [ "$db" = dalywave ] && docker stop $pg >/dev/null ;;
token) cat "$dir/token" ;;
*) sed -n 2,8p "$0"; exit 1 ;;
esac
