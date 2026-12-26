# Собирает DalyWave для Windows вместе с загрузчиком: apps/windows/dist/bundle/nsis/DalyWave_<версия>_x64-setup.exe
#   powershell -File apps/windows/scripts/pack.ps1 -Sidecar services/fetcher/dist/sidecar [-Version 0.2.0] [-Dev]
# Нужны .NET SDK 10 и Rust с целью x86_64-pc-windows-msvc. Загрузчик собирает services/fetcher/sidecar/build-windows.ps1.
# Имя и папка — как у прежнего установщика: дальше его подписывает и выпускает тот же путь —
#   cargo tauri signer sign --private-key-path ~/.tauri/dalywave-updater.key --app-version <версия> <файл>
#   bun apps/shell/scripts/release.ts --target x86_64-pc-windows-msvc --bundle apps/windows/dist/bundle
# Сам этот скрипт ничего не подписывает и не публикует. -Dev — отдельная «DalyWave Dev» со своими папками и записями.
param([string]$Sidecar, [string]$Version, [switch]$Dev)
$ErrorActionPreference = 'Stop'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = 1; $env:DOTNET_NOLOGO = 1
$win = Split-Path $PSScriptRoot; $root = Split-Path (Split-Path $win)
# Версия одна на все приложения компьютера: apps/shell/scripts/bump-version.sh
if (!$Version) { $Version = [regex]::Match((Get-Content "$root/apps/shell/Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value }
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "версия «$Version» не похожа на 1.2.3" }
if (!$Sidecar) { $Sidecar = "$root/services/fetcher/dist/sidecar" }
$triple = 'x86_64-pc-windows-msvc'; $shipped = if ($Dev) { 'false' } else { 'true' }
$work = "$win/dist/work"; $app = "$work/app"; $out = "$win/dist/bundle/nsis"
# Ход сборки cargo пишет в поток ошибок, и со «Stop» PowerShell 5 принял бы его за сбой: смотрим только на код выхода
function Run([string]$what, [scriptblock]$do) { Write-Host $what; $ErrorActionPreference = 'Continue'; & $do; if ($LASTEXITCODE) { throw "$what — не вышло ($LASTEXITCODE)" } }

# Версия SDK закреплена в apps/windows/global.json, а dotnet ищет его от текущей папки. Новый SDK строже и сборку не пропускает
function Net { Push-Location $win; try { & dotnet @args } finally { Pop-Location } }

# Загрузчик: в сборке у программ имя с целью, в поставленном приложении — без него
$tools = @{}
foreach ($n in 'dalywave-fetcher', 'deno', 'ffmpeg', 'ffprobe', 'fpcalc') {
    $f = "$Sidecar/$n-$triple.exe", "$Sidecar/$n.exe" | ? { Test-Path $_ } | select -First 1
    if (!$f) { throw "нет $n в $Sidecar — соберите загрузчик: services/fetcher/sidecar/build-windows.ps1" }
    $tools[$n] = $f
}
$bgutil = "$Sidecar/resources/bgutil-server", "$Sidecar/bgutil-server" | ? { Test-Path $_ } | select -First 1
if (!$bgutil) { throw "нет bgutil-server в $Sidecar" }

# SDK может лежать рядом с исходниками, без установки в систему
$own = Join-Path (Split-Path $root) 'dotnet'
if (Test-Path "$own/dotnet.exe") { $env:PATH = "$own;$env:PATH" }
if (Test-Path "$win/dist") { Remove-Item "$win/dist" -Recurse -Force }
New-Item -ItemType Directory -Force $app, $out | Out-Null
# Шифрованию нужен ассемблер NASM; не установлен — берём готовые куски из самого крейта
$env:AWS_LC_SYS_PREBUILT_NASM = 1
# Ключи компилятора лежат в crates/client/.cargo: cargo находит их только из этой папки
Push-Location "$root/crates/client"
try { Run 'Ядро' { cargo build --release -p dalywave-ffi } } finally { Pop-Location }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root/crates/client/target" }
Run 'Приложение' { Net publish "$win/App" -c Release -o $app "-p:Version=$Version" "-p:Shipped=$shipped" "-p:CoreDll=$target/release/dalywave.dll" -v q }
Get-ChildItem $app -Recurse -Include *.pdb, *.xml | Remove-Item
# Ядру нужны библиотеки Visual C++. На чистой Windows их нет, поэтому кладём рядом — Microsoft разрешает раздавать их так
$crt = Get-ChildItem "${env:ProgramFiles(x86)}/Microsoft Visual Studio/*/*/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT", "$env:ProgramFiles/Microsoft Visual Studio/*/*/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT" -Directory -EA 0 | Sort-Object { $_.Parent.Parent.Name } | Select-Object -Last 1
if (!$crt) { throw 'нет VC/Redist в Visual Studio Build Tools: без него приложение не откроется на чистой Windows' }
Copy-Item "$crt/msvcp140.dll", "$crt/vcruntime140.dll", "$crt/vcruntime140_1.dll" $app
# WinUI везёт с собой подсказки на девяноста языках: оставляем те, на которых говорит DalyWave
Get-ChildItem $app -Directory | ? { $_.Name -match '^[a-z]{2,3}-' -and $_.Name -notin 'en-us', 'en-GB', 'ru-RU', 'uk-UA' } | Remove-Item -Recurse
foreach ($n in 'DalyWave.pri', 'dalywave-core.dll', 'msvcp140.dll', 'vcruntime140.dll') { if (!(Test-Path "$app/$n")) { throw "в сборку не попал ${n}: приложение не откроется" } }
foreach ($n in $tools.Keys) { Copy-Item $tools[$n] "$app/$n.exe" }
Copy-Item $bgutil "$app/bgutil-server" -Recurse

$setup = @("-p:Version=$Version", "-p:Shipped=$shipped", '-c', 'Release', '-v', 'q')
Run 'Программа удаления' { Net build "$win/Setup" -o "$work/uninstall" @setup }
Copy-Item "$work/uninstall/DalyWaveSetup.exe" "$app/uninstall.exe"
Write-Host 'Сжатие'
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($app, "$work/app.zip", 'Optimal', $false)
# Прежняя сборка без начинки не должна сойти за готовую
Remove-Item "$win/Setup/obj" -Recurse -Force
Run 'Установщик' { Net build "$win/Setup" -o "$work/setup" "-p:Payload=$work/app.zip" @setup }
$file = "$out/DalyWave_${Version}_x64-setup.exe"
Copy-Item "$work/setup/DalyWaveSetup.exe" $file -Force
Remove-Item $work -Recurse -Force
Write-Host ('Готово: {0} ({1:N0} МБ)' -f $file, ((Get-Item $file).Length / 1MB))
