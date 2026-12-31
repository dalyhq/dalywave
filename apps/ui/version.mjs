import { readFileSync } from 'node:fs'
import { join } from 'node:path'

/** Версия одна на весь проект: по ней ошибку сайта относят к выпуску */
export const version = /^version = "(.+)"/m.exec(readFileSync(join(import.meta.dirname, '../../Cargo.toml'), 'utf8'))?.[1] ?? '0.0.0'
