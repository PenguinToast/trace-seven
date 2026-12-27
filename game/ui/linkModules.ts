import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { basename } from 'node:path'
import { build, type Metafile, type OutputFile } from 'esbuild-wasm'
import type { BrowserMaps } from './browserMaps.ts'

// esbuild splits shared dependencies into separate chunks. Rebundle the
// shared exports with the UI entry. The shell loads the independent data
// catalog first. Optional modules import those exact bindings (including
// React, context objects and the catalog) from the already-verified entry.
// Their hashes live in HTML to avoid a cycle in the SHA-256 references.
export async function linkModules(files: OutputFile[], meta: Metafile, maps?: BrowserMaps) {
  maps?.chunks(files)
  const sources = new Map(files.map(file => [basename(file.path), file.text]))
  const main = 'main.js'
  const features = new Map<string, string>()
  const shared = new Map<string, string[]>()
  for (const [path, output] of Object.entries(meta.outputs)) {
    const name = basename(path)
    if (!path.endsWith('.js') || name === main) continue
    if (output.entryPoint) features.set(name, basename(output.entryPoint).split('.')[0])
    else shared.set(name, output.exports)
  }
  if (new Set(features.values()).size !== features.size) throw Error('Duplicate feature name')

  // Rewrite only esbuild's literal dynamic edges, never paths in source
  // modules. Verify each edge against its metafile before rebundling.
  sources.set('loader.ts', await readFile(new URL('./loadModule.ts', import.meta.url), 'utf8'))
  shared.set('loader.ts', ['loadModule'])
  for (const [path, output] of Object.entries(meta.outputs)) {
    const dynamic = new Set(output.imports.filter(edge => edge.kind === 'dynamic-import').map(edge => basename(edge.path)))
    if (!dynamic.size) continue
    let code = sources.get(basename(path))!
    for (const target of dynamic) {
      const name = features.get(target)
      const expression = 'import("./' + target + '")'
      if (!name || !code.includes(expression)) throw Error('Unknown dynamic import: ' + target)
      const replacement = '__loadFeature__(' + JSON.stringify(name) + ')'
      maps?.rewrite(basename(path), code, expression, replacement)
      code = code.replaceAll(expression, replacement)
    }
    sources.set(basename(path), 'import { loadModule as __loadFeature__ } from "./loader.ts";\n' + code)
  }

  const bridges = new Map<string, string>()
  let core = sources.get(main)!
  for (const [name, exports] of shared) {
    const aliases = exports.map((_, i) => 's' + bridges.size + '_' + i)
    core += '\nexport {' + exports.map((key, i) => key + ' as ' + aliases[i]).join() + '} from "./' + name + '";'
    bridges.set(name, 'export {' + exports.map((key, i) => aliases[i] + ' as ' + key).join() + '} from ')
  }
  sources.set(main, core)

  async function bundle(entry: string) {
    const { outputFiles } = await build({
      entryPoints: [entry], bundle: true, write: false, minify: true, format: 'esm', target: 'es2022', charset: 'utf8',
      ...(maps && { outfile: 'linked.js', sourcemap: 'external', sourcesContent: false }),
      plugins: [{
        name: 'browser-modules',
        setup(b) {
          b.onResolve({ filter: /.*/ }, ({ path }) => path.startsWith('/static/')
            ? { path, external: true } : { path: basename(path), namespace: 'chunks' })
          b.onLoad({ filter: /.*/, namespace: 'chunks' }, ({ path }) =>
            ({ contents: sources.get(path)!, loader: path.endsWith('.ts') ? 'ts' : 'js' }))
        },
      }],
    })
    return maps ? maps.linked(outputFiles) : outputFiles[0].text
  }
  const js = await bundle(main)
  const digest = createHash('sha256').update(js).digest('hex')
  for (const [name, bridge] of bridges) sources.set(name, bridge + '"/static/' + digest + '.js";')
  const modules = new Map<string, string>()
  for (const [entry, name] of features) modules.set(name, await bundle(entry))
  return { js, modules }
}
