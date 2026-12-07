// Production builds ship the lowered modules, never the compiler. A local
// checkout also supports direct Node/Bun entry points without a build step.
import { existsSync, readFileSync, statSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'
import type { Match } from '../engine.ts'

const root = fileURLToPath(new URL('../', import.meta.url))
function stale() {
  try {
    const manifest = resolve(root, '.rules/manifest.json')
    const stamp = statSync(manifest).mtimeMs
    const files: string[] = JSON.parse(readFileSync(manifest, 'utf8'))
    return ['engine/compile.mjs', 'package-lock.json', ...files].some(f => statSync(resolve(root, f)).mtimeMs > stamp) ||
      files.some(f => !existsSync(resolve(root, '.rules', f.replace(/\.ts$/, '.mjs'))))
  } catch { return true }
}
if (process.env.NODE_ENV !== 'production' && stale()) {
  const compiler = '../engine/compile.mjs'
  ;(await import(compiler)).compileRules()
}

const load = (file: string) => import('../.rules/' + file + '.mjs')
export const Game: typeof Match = (await load('engine/match')).Match
export const { choiceValue, sourcePiece, registry } = await load('engine/api')
