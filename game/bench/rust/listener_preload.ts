/** bun --preload ./bench/rust/listener_preload.ts bench/rust/oracle.ts --listeners ... */
import { readFileSync } from 'node:fs'
import * as modules from 'node:module'
import { fileURLToPath } from 'node:url'
import { instrument } from './listener_trace.ts'

const targets = (['reactions', 'match'] as const).map(name => {
  const url = new URL('../../engine/' + name + '.ts', import.meta.url)
  return { name, href: url.href, path: fileURLToPath(url) }
})
const load = (target: typeof targets[number]) => instrument(readFileSync(target.path, 'utf8'), target.name)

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
      build.onLoad({ filter: /[\\/]engine[\\/](?:reactions|match)\.ts$/ }, ({ path }) => {
        const target = targets.find(t => t.path === path)
        return target ? { contents: load(target), loader: 'ts' } : undefined
      })
    },
  })
} else {
  modules.registerHooks({ load(url, context, next) {
    const target = targets.find(t => t.href === url)
    return target
      ? { format: 'module-typescript', shortCircuit: true, source: load(target) }
      : next(url, context)
  } })
}
