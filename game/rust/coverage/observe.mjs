// Optional preload inside a test worker. Store source locations, registered
// titles, loop ordinals and recognized public catalogue keys. Never serialize
// arbitrary objects or assertion arguments (which may include private game state).
import { AsyncLocalStorage } from 'node:async_hooks'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { fileURLToPath } from 'node:url'
import { relative } from 'node:path'
import { types } from 'node:util'

if (!process.permission || ['net', 'child', 'worker', 'fs.read', 'fs.write'].some(p => process.permission.has(p)))
  throw Error('Run inventory probes with rust/coverage/collect.mjs in a permission-restricted test process')

const root = fileURLToPath(new URL('../../', import.meta.url))
const folder = root + 'rust/target/test-coverage/'
const context = new AsyncLocalStorage()
const records = new Map()
const hashes = {}
let collector
let publicKeys

function iteration(site, index, item) {
  const id = item && typeof item === 'object' && !types.isProxy(item)
    ? Object.getOwnPropertyDescriptor(item, 'id')?.value : item
  if (typeof id === 'string') {
    if (!publicKeys) {
      publicKeys = new Set()
      for (const file of ['cards', 'historicalCards', 'rebootCards']) {
        for (const c of JSON.parse(readFileSync(root + 'data/' + file + '.json'))) {
          publicKeys.add(c.id)
          for (const format of c.formats ?? []) publicKeys.add(format)
        }
      }
    }
    if (publicKeys.has(id)) return [site, index, id]
  }
  return [site, index]
}

globalThis.__t7Inventory = {
  register(at, test) {
    return (...args) => {
      const fn = args.at(-1)
      if (typeof fn === 'function') {
        const title = args[0]
        // Preserve arity. Node distinguishes callbacks from promise-based tests.
        const wrap = function (...inputs) {
          const entry = { at, title, hits: new Map() }
          const file = at.split(':')[0]
          if (!records.has(file)) records.set(file, [])
          records.get(file).push(entry)
          return context.run({ entry, path: [] }, () => Reflect.apply(fn, this, inputs))
        }
        Object.defineProperty(wrap, 'length', { value: fn.length })
        args[args.length - 1] = wrap
      }
      return test(...args)
    }
  },
  hit(check, receiver) {
    const current = context.getStore()
    if (!current) return receiver
    const { entry, path } = current
    const key = JSON.stringify([check, path])
    entry.hits.set(key, (entry.hits.get(key) ?? 0) + 1)
    return receiver
  },
  enter(site, index) {
    context.getStore()?.path.push([site, Number.isSafeInteger(index) ? index : null])
  },
  leave() { context.getStore()?.path.pop() },
  *loop(site, items) {
    const current = context.getStore()
    let i = 0
    for (const item of items) {
      current?.path.push(iteration(site, i++, item))
      try { yield item } finally { current?.path.pop() }
    }
  },
  each(site, callback) {
    return function (item, index, items) {
      const current = context.getStore()
      if (!current) return callback.call(this, item, index, items)
      const path = [...current.path, iteration(site, index, item)]
      return context.run({ ...current, path }, () => callback.call(this, item, index, items))
    }
  },
}

registerHooks({
  load(url, context, next) {
    if (!url.startsWith('file:') || !url.endsWith('.ts')) return next(url, context)
    const file = relative(root, fileURLToPath(url))
    if (!file.startsWith('tests/')) return next(url, context)
    const { hash, edits, collector: version } = JSON.parse(readFileSync(folder + 'plans/' + file + '.json'))
    collector ??= version
    if (!version || collector !== version) throw Error('Mixed observation plans for ' + file)
    const code = readFileSync(new URL(url), 'utf8')
    if (hash !== createHash('sha256').update(code).digest('hex').slice(0, 24))
      throw Error('Run report.mjs --prepare again for ' + file)
    hashes[file] = hash
    const insertions = new Map()
    for (const [start, end, before, after] of edits) {
      insertions.set(start, (insertions.get(start) ?? '') + before)
      insertions.set(end, after + (insertions.get(end) ?? ''))
    }
    let source = '', pos = 0
    for (const [index, text] of [...insertions].sort(([a], [b]) => a - b)) {
      source += code.slice(pos, index) + text
      pos = index
    }
    return { shortCircuit: true, format: 'module-typescript', source: source + code.slice(pos) }
  },
})

process.once('exit', code => {
  if (code !== 0) return
  for (const [file, tests] of records) {
    const runs = tests.map(({ at, title, hits }) => ({ at, title,
      hits: [...hits].map(([key, count]) => [...JSON.parse(key), count]) }))
    writeFileSync(folder + 'runs/' + file + '.json', JSON.stringify({ collector, hashes, runs }))
  }
})
