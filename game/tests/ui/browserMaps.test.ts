import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { basename, resolve } from 'node:path'
import test from 'node:test'
import { build } from 'esbuild-wasm'
import { BrowserMaps } from '../../ui/browserMaps.ts'
import { linkModules } from '../../ui/linkModules.ts'

test('private browser maps preserve published bytes and follow dynamic imports across both passes', async () => {
  const inputs: Record<string, string> = {
    'main.ts': `import { common } from './shared.ts'
      export const first = () => import('./later.ts')
      export const second = () => import('./last.ts')
      export const again = () => import('./later.ts')
      export function run() {
        common('😀')
        throw Error('main failure')
      }`,
    'later.ts': `import { common } from './shared.ts'
      export const more = () => import('./last.ts')
      export function lazy() {
        common('loaded')
        throw Error('lazy failure')
      }`,
    'last.ts': 'export const done = true',
    'shared.ts': `export function common(value: string) {
      if (value.length === 0) throw Error('shared failure')
    }`,
  }
  async function compile(maps?: BrowserMaps) {
    const { outputFiles, metafile } = await build({
      entryPoints: ['main.ts'], bundle: true, write: false, minify: true, format: 'esm', target: 'es2022',
      splitting: true, metafile: true, outdir: 'browser', sourcemap: maps ? 'external' : false, sourcesContent: false,
      plugins: [{
        name: 'fixture',
        setup(b) {
          b.onResolve({ filter: /.*/ }, ({ path }) => ({ path: resolve(path) }))
          b.onLoad({ filter: /.*/ }, ({ path }) => ({ contents: inputs[basename(path)], loader: 'ts' }))
        },
      }],
    })
    return linkModules(outputFiles, metafile, maps)
  }
  const maps = new BrowserMaps()
  const { js, modules } = await compile(maps)
  assert.deepEqual({ js, modules }, await compile())
  for (const [script, token, expected] of [
    [js, '"main failure"', /^main\.ts:7:21$/],
    [js, '"shared failure"', /^shared\.ts:2:43$/],
    [modules.get('later')!, '"lazy failure"', /^later\.ts:5:21$/],
    [js, 'document.createElement("script")', /^ui\/loadModule\.ts:/],
  ] as const) {
    const hash = createHash('sha256').update(script).digest('hex').slice(0, 12)
    const index = script.indexOf(token)
    assert(index >= 0)
    const lines = script.slice(0, index).split('\n')
    const position = maps.resolve(hash, lines.length, lines.at(-1)!.length + 1)
    assert.match(position, expected)
    assert.throws(() => maps.resolve(hash, 1, script.length + 1), /outside/)
  }
  assert.throws(() => maps.resolve('0123456789ab', 1, 1), /matching script/)
})
