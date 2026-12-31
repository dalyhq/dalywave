#!/usr/bin/env bun
// Приложения — в выпуск GitHub. Серверы Wave забирают их оттуда сами и раздают своим людям
// (crates/server/src/app_updates.rs), поэтому имена файлов здесь — договор: по ним сервер узнаёт платформу.
//
//   bun apps/shell/scripts/github.ts            собрать файлы в target/github/<версия> и проверить
//   bun apps/shell/scripts/github.ts --upload   то же и положить в черновик выпуска v<версия>
//   … --only windows                            одна платформа: mac, mac-intel, windows, android, streamdeck
//
// Сами приложения уже собраны (docs/releasing.md). Нет подписи обновления — ставится ключом из UPDATER_KEY или
// TAURI_SIGNING_PRIVATE_KEY. Черновик никто не видит: серверы узнают о версии, когда его опубликуют.
import { spawnSync } from 'node:child_process'
import { createHash, createPublicKey, verify } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join } from 'node:path'

const root = join(import.meta.dir, '../../..')
const read = (path: string) => readFileSync(join(root, path), 'utf8')
function fail(message: string): never {
  console.error(`github: ${message}`)
  process.exit(1)
}
function run(cmd: string, args: string[], env: Record<string, string> = {}): string {
  const r = spawnSync(cmd, args, { cwd: root, encoding: 'utf8', env: { ...process.env, ...env } })
  if (r.status !== 0) fail(`${cmd} ${args[0]}: ${(r.stderr || r.error?.message || '').trim()}`)
  return r.stdout.trim()
}

const version = read('apps/shell/Cargo.toml').match(/^version = "([^"]+)"/m)?.[1] ?? fail('нет версии в apps/shell/Cargo.toml')
// Тот же ключ, что зашит в приложениях: подпись другим они не примут
const pinned = read('crates/client/desktop/src/updates.rs').match(/PUBLIC_KEY: &str = "([^"]+)"/)?.[1] ?? fail('нет PUBLIC_KEY в updates.rs')
const only = process.argv.includes('--only') ? process.argv[process.argv.indexOf('--only') + 1] : undefined

const mac = 'apps/apple/dist/bundle'
/** Что в выпуске: имя на GitHub, где лежит после сборки, нужна ли подпись обновления. */
const files: { platform: string, name: string, from: string, signed?: boolean }[] = [
  ...[['mac', 'aarch64', ''], ['mac-intel', 'x86_64', '-Intel']].flatMap(([platform, arch, suffix]) => existsSync(join(root, `${mac}/dmg/DalyWave_${version}_${arch}.dmg`)) || platform === 'mac'
    ? [
        { platform: platform!, name: `DalyWave-${version}${suffix}.dmg`, from: `${mac}/dmg/DalyWave_${version}_${arch}.dmg` },
        { platform: platform!, name: `DalyWave-${version}${suffix}.app.tar.gz`, from: `${mac}/macos/DalyWave.app.tar.gz`, signed: true },
      ]
    : []),
  { platform: 'windows', name: `DalyWave-${version}-Setup.exe`, from: `apps/windows/dist/bundle/nsis/DalyWave_${version}_x64-setup.exe`, signed: true },
  { platform: 'android', name: `DalyWave-${version}.apk`, from: 'apps/android/app/build/outputs/apk/release/app-release.apk' },
  { platform: 'streamdeck', name: `DalyWave-${version}.streamDeckPlugin`, from: 'apps/streamdeck/dist/rest.daly.wave.streamDeckPlugin' },
]

/** Подпись minisign: сошлась с ключом из приложений и сделана для этой версии. */
function check(file: string, sig: string): void {
  const lines = (b64: string) => Buffer.from(b64, 'base64').toString('utf8').split('\n')
  const key = Buffer.from(lines(pinned)[1]!, 'base64').subarray(10)
  const pub = createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key]), format: 'der', type: 'spki' })
  const [, own, comment = '', whole] = lines(sig)
  const mark = Buffer.from(own ?? '', 'base64').subarray(10)
  const trusted = comment.replace(/^trusted comment: /, '')
  const digest = createHash('blake2b512').update(readFileSync(file)).digest()
  const ok = verify(null, digest, pub, mark) && verify(null, Buffer.concat([mark, Buffer.from(trusted)]), pub, Buffer.from(whole ?? '', 'base64'))
  if (!ok) fail(`${basename(file)}: подпись не сошлась с ключом приложений`)
  const signed = trusted.split('\t').find(f => f.startsWith('version:'))?.slice(8)
  if (signed !== version) fail(`${basename(file)}: подписана версия ${signed ?? '?'}, а выпускается ${version}`)
}

function sign(file: string): string {
  const key = process.env.UPDATER_KEY || join(homedir(), '.tauri/dalywave-updater.key')
  const args = ['tauri', 'signer', 'sign', '--app-version', version]
  if (process.env.TAURI_SIGNING_PRIVATE_KEY) run('cargo', [...args, file])
  else {
    if (!existsSync(key)) fail(`${basename(file)} не подписан, а ключа ${key} нет`)
    const password = run('security', ['find-generic-password', '-s', 'dalywave-updater-key', '-a', process.env.USER ?? '', '-w'])
    run('cargo', [...args, '--private-key-path', key, file], { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password })
  }
  return readFileSync(`${file}.sig`, 'utf8').trim()
}

/** Версия внутри файла: забытая старая сборка не уйдёт под новым номером. */
function built(platform: string, from: string): string | undefined {
  if (platform.startsWith('mac')) return run('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', join(root, mac, 'macos/DalyWave.app/Contents/Info.plist')])
  if (platform === 'streamdeck') return String(JSON.parse(run('unzip', ['-p', from, 'rest.daly.wave.sdPlugin/manifest.json'])).Version).split('.').slice(0, 3).join('.')
  if (platform === 'android') return JSON.parse(readFileSync(join(from, '../output-metadata.json'), 'utf8')).elements[0].versionName
  return undefined // у Windows версия — в самом имени
}

const out = join(root, 'target/github', version)
mkdirSync(out, { recursive: true })
const ready: string[] = []
for (const f of files.filter(f => !only || f.platform === only)) {
  const from = join(root, f.from)
  if (!existsSync(from)) {
    if (only) fail(`нет ${f.from}`)
    console.warn(`нет ${f.from} — ${f.platform} в выпуск не попадёт`)
    continue
  }
  const inside = built(f.platform, from)
  if (inside !== undefined && inside !== version) fail(`${f.from}: внутри версия ${inside}, а выпускается ${version}`)
  const to = join(out, f.name)
  copyFileSync(from, to)
  ready.push(to)
  if (f.signed) {
    const sig = existsSync(`${from}.sig`) && statSync(`${from}.sig`).mtimeMs >= statSync(from).mtimeMs ? readFileSync(`${from}.sig`, 'utf8').trim() : sign(to)
    check(to, sig)
    writeFileSync(`${to}.sig`, sig)
    ready.push(`${to}.sig`)
  }
}
if (!ready.length) fail('собирать нечего')
for (const path of ready) console.log(`${(statSync(path).size / 1048576).toFixed(1).padStart(7)} МБ  ${basename(path)}`)
if (!process.argv.includes('--upload')) process.exit(0)

const repo = process.env.GITHUB_REPOSITORY || 'dalyhq/dalywave'
const tag = `v${version}`
const view = spawnSync('gh', ['release', 'view', tag, '--repo', repo, '--json', 'isDraft', '--jq', '.isDraft'], { encoding: 'utf8' })
if (view.status !== 0) run('gh', ['release', 'create', tag, '--repo', repo, '--draft', '--verify-tag', '--title', `DalyWave ${version}`, '--notes', '## What\'s new\n\n- …\n'])
// Серверы уже могли забрать файлы: в опубликованном выпуске их не меняют, выпускают следующую версию
else if (view.stdout.trim() !== 'true') fail(`${tag} уже опубликован: исправление — новая версия`)
run('gh', ['release', 'upload', tag, '--repo', repo, '--clobber', ...ready])
// Общие суммы — по всему, что уже в черновике: Windows кладёт CI, остальное — этот Mac
const sums = JSON.parse(run('gh', ['release', 'view', tag, '--repo', repo, '--json', 'assets'])).assets
  .filter((a: { name: string }) => a.name !== 'SHA256SUMS' && !a.name.endsWith('.sig'))
  .map((a: { name: string, digest: string }) => `${a.digest.replace('sha256:', '')}  ${a.name}`).sort()
writeFileSync(join(out, 'SHA256SUMS'), `${sums.join('\n')}\n`)
run('gh', ['release', 'upload', tag, '--repo', repo, '--clobber', join(out, 'SHA256SUMS')])
console.log(`в черновике ${tag}: https://github.com/${repo}/releases`)
