# DalyWave: службы компьютеров в ядре

Загрузчик музыки, домашний агент, обучение вкуса, статус в Discord, обновления и ответ заставке — `crates/client/desktop`.
Крейт подключён к ядру только на macOS и Windows; на телефонах этих вызовов нет (`invalid`, «нет вызова»).
Вызовы, события и ошибки идут той же границей: `dw_call`, `event`, `{status, code, message}`.

Перенесено из `apps/shell/src/{downloader,trainer,discord,updates,screensaver}.rs`: паузы, коды, папки, имена
файлов и записи связки ключей те же — данные и токен загрузчика приложения 0.1.19 подхватываются.

## Конфиг

Необязательный объект `desktop` в конфиге `dw_start`. Нет ключа — службы нет, и она так и отвечает.

| Ключ | Что это | Нет ключа |
|---|---|---|
| `fetcherPath` | программа `dalywave-fetcher`; рядом — deno, ffmpeg, ffprobe, fpcalc | `downloader.*` → ошибка `unsupported` |
| `potDir` | папка `bgutil-server` | macOS — `../Resources/bgutil-server` от программы, Windows — рядом с ней |
| `fetcherDir`, `fetcherLog` | данные и журнал загрузчика | папки прежнего приложения (ниже) |
| `appPath` | что обновлять: `DalyWave.app` или `DalyWave.exe` | `updates.*` → `unsupported`; в отладочных сборках не передавать |
| `cacheDir` | кэш приложения | `~/Library/Caches/rest.daly.wave`, `%LOCALAPPDATA%\rest.daly.wave` |
| `updateServer` | единственный сервер обновлений — для стенда | сначала сервер слушателя, затем `https://wave.daly.rest` |
| `saverPath` | `DalyWave.saver` внутри приложения (macOS) | заставка недоступна, порт 47815 не открывается |
| `sharedDir` | общая папка приложений Daly с `agent.json`, `agent.lock`, `agent.sock` | Windows — `%APPDATA%\Daly`; macOS — `home.*` → `unsupported`: папку группы приложений знает только приложение |
| `discordClientId` | id приложения Discord, прежний — `1570333340383445002` | `available: false`; переменная `DALYWAVE_DISCORD_CLIENT_ID` важнее |

Папки загрузчика: `~/Library/Application Support/DalyWave/fetcher` и `~/Library/Logs/DalyWave/fetcher.log`;
`%LOCALAPPDATA%\DalyWave\fetcher` и `%LOCALAPPDATA%\DalyWave\logs\fetcher.log`.

Выбор человека — там же, где у прежнего приложения: `downloaderEnabled`, `downloaderPaused` и `tasteTraining` в
`settings.json`, Discord — в `discord.json` той же папки (`configDir`).

## Вызовы

| Вызов | Тело | Ответ |
|---|---|---|
| `downloader.state` | — | снимок загрузчика |
| `downloader.setEnabled` | `{enabled}` | снимок |
| `downloader.setPaused` | `{paused}` | снимок; текущий трек доделывается |
| `downloader.recreateToken` | — | снимок; только при `token-rejected`, иначе `invalid` |
| `downloader.openLog` | — | `null`; журнал или его папку открывает само ядро |
| `home.state` | — | снимок домашнего агента |
| `home.setEnabled` | `{enabled}` | снимок; первое включение привязывает компьютер через сервер (`POST /api/me/hub/computer`) |
| `home.allow` | `{homeNetwork?, thisComputer?}` | снимок; куда агенту можно кроме интернета |
| `trainer.state` | — | снимок обучения |
| `trainer.setEnabled` | `{enabled: true \| false \| null}` | снимок; `null` — «решает сервер» |
| `discord.state` | — | `{available, enabled, connected}` |
| `discord.setEnabled` | `{enabled}` | то же; события нет — перечитывать, пока раздел открыт |
| `updates.state` | — | снимок обновления |
| `updates.check` | — | `{version, currentVersion, notes, date}` или `null`; ждёт и скачивания, ход — событием |
| `updates.install` | — | `null`, затем событие `updates.restart` |
| `screensaver.state` | — | `{available, installed}` |
| `screensaver.install` | — | то же; копирует в `~/Library/Screen Savers` и открывает настройки заставки |

Коды ошибок: `unsupported`, `invalid`, `internal`, `update` (проверка, скачивание, подпись, установка);
у `home.setEnabled` ещё `signed-out`, `no_hub`, `no_hub_account`, `hub_unreachable`.

## События

`downloader.state`, `trainer.state`, `updates.state`, `home.state` — тот же снимок целиком при каждой перемене.

`updates.restart` `{relaunch}` — обновление поставлено (macOS) или установщик запущен (Windows), приложению пора
закрыться обычным путём, через `dw_close`. `relaunch: true` — после этого запустить себя заново; `false` — просто выйти:
новую версию запустит установщик. Само ядро процесс не завершает.

## Снимки

**Загрузчик**: `enabled`, `paused`, `phase`, `status`, `server`, `workerName`, `logFile`, `version`, `ytDlp`,
`error {code, message}`, `retryAtMs`, `summary`, `canPause`.

- `phase`: `disabled`, `signed-out`, `forbidden` (токен заводит только администратор), `provisioning`, `starting`,
  `running`, `stopping`, `restarting` (снова — в `retryAtMs`), `token-rejected`, `broken`.
- `status` — последнее событие `status` загрузчика как есть (`services/fetcher/SIDECAR.md`), только пока он работает.
- `error.code`: `keychain`, `server_unreachable`, `server_error`, `not_installed`, `bad_arguments`, `no_token`,
  `token_rejected`, `tools_missing`, `exited`, `crashed`.
- `summary` — `phase` и `status` одним словом для строки меню и трея: `{kind}`, где `kind` — `disabled`, `signed-out`,
  `forbidden`, `starting`, `idle`, `working`, `paused`, `offline`, `resting`, `stopping`, `restarting`,
  `token-rejected`, `broken`. У `working` ещё `track`, `artist`, `percent` (0–100, всё задание) и `finishing` (пауза
  попрошена, трек доделывается). `canPause` — показывать ли «Пауза / Продолжить».

**Домашний агент**: `phase`, `reason`, `hub`, `url`, `enabled`, `through`, `primary`, `foreign`, `homeNetwork`, `thisComputer`.

- Агент — `vendor/dalyhub/agent`, один на компьютер и общий с DalyCinema: работает в том приложении, которое открыли первым,
  закрыли его — подхватывает другое. `through` — в каком он сейчас, если не в этом.
- `phase`: `no-hub` (сервер без DalyHub или нет входа — раздел не показывать), `no-account` (человек входит не через Хаб),
  `off`, `connecting`, `active`, `standby` (работает другой компьютер, он в `primary`), `offline`, `refused` (почему — в `reason`:
  `unlinked`, `broken`, `replaced`, `old_agent`, `insecure`).
- `foreign` — компьютер привязан к другому человеку; включить значит забрать его себе, без прежних разрешений.
- Вышли из аккаунта — привязка остаётся, пока тот же человек вошёл в DalyCinema на этом компьютере, иначе стирается.

**Обучение**: `enabled` (`null` — не выбирали), `phase` (`off`, `idle`, `on-battery`, `busy`, `signed-out`, `fetching`,
`training`, `sending`), `last` — `{atMs, outcome, rows, tookMs, note}` или `null`; `outcome` — `active`, `kept`, `failed`.

**Обновление**: `status` (`idle`, `checking`, `downloading`, `ready`, `installing`, `failed`), `currentVersion`, `update`,
`downloadedBytes`, `totalBytes`, `checkedAtMs`, `error` (текст), `installOnQuit` (`true` на macOS).

## Обновления

`GET /api/updates/{darwin|windows}/{aarch64|x86_64}/{version}`: 204 — новее нет, 200 — `{version, notes, pub_date, url,
signature}`. Спрашивается сервер слушателя, затем wave.daly.rest: чужой сервер может быть старым. Первая проверка — через 20 с после запуска, затем раз в 6 часов; найденное скачивается в фоне. Ключ minisign
и формат — от tauri-plugin-updater: `.app.tar.gz` с одной папкой `.app` внутри и установщик NSIS `.exe`. Версия обязана
быть в подписанном комментарии (`version:`), её пишет `tauri signer sign --app-version`. Старые и новые приложения
обновляются друг до друга.

macOS: приложение заменяется целиком за один шаг; в папке без прав при установке кнопкой система спросит пароль
администратора, при выходе — нет, обновление дождётся следующего раза. Windows: установщик запускается с `/P /UPDATE /R`
и прежними аргументами приложения — его хозяин даёт сам, тем же NSIS, что и раньше, или понимающим эти ключи.

## Закрытие

`dw_close` на компьютере — только при настоящем выходе, не при скрытии окна: загрузчик останавливается насовсем.
Порядок: досчитать прослушивание и отправить (до 3,5 с) → вернуть задание загрузчика серверу и остановить его (до 15 с,
затем SIGKILL всей группе, всего до 18 с) → на macOS поставить готовое обновление (до 30 с). Обычно это доли секунды, но
окно надо спрятать до вызова и звать его не из главного потока. Затем `dw_stop`.

Приложение упало или закрылось без `dw_close` — загрузчик видит закрытый stdin и выходит сам.
