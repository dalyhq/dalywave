# DalyWave in one container

In Ukrainian: [all-in-one.uk.md](all-in-one.uk.md)

`ghcr.io/dalyhq/all-in-one` is one container with everything DalyWave needs: the API with the web
interface, the background worker, PostgreSQL and daily database backups. It suits a NAS or a home
server where you add apps one container at a time: Unraid, CasaOS, Synology, plain `docker run`.

Take [Docker Compose](install.md) instead if you are comfortable with it, want sound analysis or the
downloader right away, or plan to move the database to another machine. You can
[switch later](#moving-between-the-two) without losing anything.

## Start

```sh
docker run -d --name dalywave --restart unless-stopped \
  -p 8400:8400 \
  -e DALYWAVE_PUBLIC_URL=http://192.168.1.20:8400 \
  -v dalywave:/data \
  -v /srv/music:/music:ro \
  ghcr.io/dalyhq/all-in-one:latest
```

Replace the address with the one you will open in the browser, exactly as it appears there, and
`/srv/music` with your music folder: it is mounted read-only and never changed. Then open the address
right away and create the administrator; until then anyone who reaches the server can do it.

There are no passwords to come up with. On the first start the container creates the database password
and the secret key and keeps them in `/data/secrets`. PostgreSQL has no network port at all.

| In the settings of your NAS | Value |
|---|---|
| Port | `8400` in the container |
| Path `/data` | database, covers, copies of tracks, backups. A local disk, not NFS or SMB |
| Path `/music` | your music folder, read-only |
| `DALYWAVE_PUBLIC_URL` | the address people open; `http://localhost:8400` if you leave it out |
| `PUID`, `PGID` | who owns `/data` and reads `/music`; `10001` by default, on Unraid `99` and `100` |

Don't use `--user`: set `PUID` and `PGID`. All other `DALYWAVE_*` settings work as in
[.env.example](../../infra/selfhost/.env.example): sign-in providers, the Deezer catalog, S3 storage,
Web Push. HTTPS is set up the same way as [with Compose](install.md#reverse-proxy-and-https); the
phone and desktop apps need it.

If the database, the API or the worker stops, the whole container exits with an error and
`--restart unless-stopped` starts it again. Its health is shown by `docker ps`.

## Sound analysis

The image doesn't include `ml`, the sound analysis service: it is large and takes up to 3 GB of memory.
Music plays without it, but the wave shuffles your library, DJ transitions and search by sound are
unavailable, and **Admin → Health** shows `ml` as down. To add it, run it next to DalyWave in a
shared network:

```sh
docker network create dalywave
docker run -d --name dalywave-ml --restart unless-stopped --network dalywave \
  --cpus 2 --memory 3g -v dalywave-ml-models:/models ghcr.io/dalyhq/ml:latest
```

Then recreate the `dalywave` container (`docker rm -f dalywave`, the data stays in the volume) with
three more options:

```sh
  --network dalywave \
  -e DALYWAVE_ML_URL=http://dalywave-ml:8403 \
  -e DALYWAVE_STORAGE_ML_URL=http://dalywave:8400 \
```

Its models have their own, non-commercial license: see
[Sound analysis models](install.md#sound-analysis-models).

## Updating

```sh
docker pull ghcr.io/dalyhq/all-in-one:latest
docker rm -f dalywave
```

Then run the same `docker run` again. The database is upgraded on start and can't go back to an older
version, so copy a fresh backup off the machine first.

The apps need nothing from you: the server takes new versions for Mac, Windows and Android from the GitHub
release within an hour and the apps people already have update themselves. `DALYWAVE_APPS_REPO=off` turns this off.

## Backups

The database is dumped to `/data/backups` ten minutes after the start and then once a day, the last 14
dumps are kept; **Admin → Backups** lists and checks them. Copy them off the machine:

```sh
docker cp dalywave:/data/backups ./backups
```

To go back to a dump, stop the container, restore and start it:

```sh
docker stop dalywave
docker run --rm -v dalywave:/data ghcr.io/dalyhq/all-in-one:latest \
  restore /data/backups/dalywave-2026-12-25.sql.gz
docker start dalywave
```

The dump is first loaded next to the current database and replaces it only if there were no errors.
Dumps of older versions and of the Compose installation work too. For a file outside the volume add
`-v "$PWD/dump.sql.gz:/dump.sql.gz:ro"` and write `restore /dump.sql.gz`.

The dump holds the library, playlists, people and listening history. Covers, clips and uploads are in
`/data/files`; copy that folder as well.

## Moving between the two

**From Compose to one container.** In the folder with `docker-compose.yml`:

```sh
docker compose stop api worker backup
docker compose exec -T db pg_dump -U dalywave --no-owner dalywave | gzip > dalywave.sql.gz
docker compose stop
docker run --rm -v dalywave_data:/from:ro -v dalywave:/data --entrypoint sh \
  ghcr.io/dalyhq/all-in-one:latest -c 'mkdir -p /data/files && cp -a /from/. /data/files/'
docker run --rm -v dalywave:/data -v "$PWD/dalywave.sql.gz:/dalywave.sql.gz:ro" \
  ghcr.io/dalyhq/all-in-one:latest restore /dalywave.sql.gz
```

Start the container as [above](#start) and add `-e DALYWAVE_SECRET_KEY=…` with the key from `.env`;
without it everyone has to sign in again.

**From one container to Compose.** Prepare `.env` as in [the guide](install.md#quick-start), but take
`DALYWAVE_SECRET_KEY` from `docker exec dalywave cat /data/secrets/secret_key`. Then:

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

Keep the old volumes until you have checked the new installation.
