/** bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --listeners ... */
import { readFileSync } from 'node:fs'
import * as modules from 'node:module'
import { fileURLToPath } from 'node:url'
import { instrument } from './listener_trace.ts'

const target = new URL('../../engine/reactions.ts', import.meta.url)
const load = () => instrument(readFileSync(target, 'utf8'))

// Bun's runtime loader and Node's synchronous hooks both operate in memory.
// Match only this checkout's engine module, never a probe or another tree.
type Builder = {
  onLoad(options: { filter: RegExp }, loader: (args: { path: string }) => { contents: string; loader: 'ts' } | undefined): void
}
const bun = Reflect.get(globalThis, 'Bun')
if (bun) {
  bun.plugin({
    name: 'trace-oracle-listeners',
    setup(build: Builder) {
      build.onLoad({ filter: /[\\/]engine[\\/]reactions\.ts$/ }, ({ path }) =>
        path === fileURLToPath(target) ? { contents: load(), loader: 'ts' } : undefined)
    },
  })
} else {
  modules.registerHooks({ load(url, context, next) {
    return url === target.href
      ? { format: 'module-typescript', shortCircuit: true, source: load() }
      : next(url, context)
  } })
}
