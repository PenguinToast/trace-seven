import { existsSync, readFileSync, readdirSync, realpathSync } from 'node:fs'
import { basename, dirname, join } from 'node:path/posix'
import { root } from './inventory.mjs'

const workspace = root + 'rust/'
const modules = /^(?<indent>[ \t]*)(?:#\[path\s*=\s*"(?<source>[^"]+)"\]\s*)?(?:pub(?:\([\w: ]+\))?\s+)?mod\s+(?<name>\w+)\s*(?<kind>[;{])/gm
const tests = /^(?<attrs>(?<indent>[ \t]*)(?:#\[ignore[^\n]*\]\s*)?#\[(?:tokio::)?test(?:\([^\n]*\))?\](?:\s|\/\/[^\n]*|#\[[^\n]*?\])*)(?:pub(?:\([\w: ]+\))?\s+)?(?:async\s+)?fn\s+(?<name>\w+)\s*\(/gm

function lane(path, attrs) {
  if (!attrs.includes('#[ignore')) return undefined
  if ((path.startsWith('server/src/') || path.startsWith('database/src/')) &&
      attrs.includes('#[ignore = "requires checkout-local PostgreSQL"]')) return 'postgres'
  if (path.startsWith('assets/src/tests/') &&
      attrs.includes('#[ignore = "requires built browser and checkout media"]')) return 'browser'
  return null
}

// Follow the workspace's Rust module declarations from each test target.
// Rustfmt puts sibling items at equal indentation, including items inside
// inline modules. #[path] selects a file without changing its module name.
function declarations() {
  const byTarget = new Map(), byName = new Map()
  const active = new Set()
  function visit(path, binary, prefix = []) {
    const file = workspace + path
    if (!existsSync(file) || realpathSync(file) !== file || active.has(path)) return
    active.add(path)
    const code = readFileSync(file, 'utf8')
    const dir = !prefix.length || basename(path) === 'mod.rs' ? dirname(path) : path.slice(0, -3)
    const items = [...code.matchAll(modules), ...code.matchAll(tests)]
    const inline = []
    for (const item of items.sort((a, b) => a.index - b.index)) {
      const { indent, source, name, kind, attrs } = item.groups
      while (inline.length && inline.at(-1).indent.length >= indent.length) inline.pop()
      if (kind === '{') {
        inline.push({ indent, name })
        continue
      }
      const nested = inline.map(m => m.name)
      const scope = [...prefix, ...nested, name]
      if (kind === ';') {
        const base = join(dir, ...nested, name)
        const child = source ? join(dirname(path), source) :
          existsSync(workspace + base + '.rs') ? base + '.rs' : base + '/mod.rs'
        visit(child, binary, scope)
        continue
      }
      const target = path + '::' + name
      const full = scope.join('::')
      if (!byTarget.has(target)) byTarget.set(target, [])
      byTarget.get(target).push({ binary, full, lane: lane(path, attrs) })
      if (!byName.has(full)) byName.set(full, [])
      byName.get(full).push(binary)
    }
    active.delete(path)
  }
  for (const crate of readdirSync(workspace)) {
    const manifest = workspace + crate + '/Cargo.toml'
    if (!existsSync(manifest)) continue
    const name = /^name\s*=\s*"([\w-]+)"/m.exec(readFileSync(manifest, 'utf8'))[1].replaceAll('-', '_')
    for (const entry of ['lib.rs', 'main.rs']) visit(crate + '/src/' + entry, name)
    const dir = crate + '/tests'
    if (existsSync(workspace + dir)) for (const entry of readdirSync(workspace + dir)) {
      if (entry.endsWith('.rs')) visit(dir + '/' + entry, entry.slice(0, -3))
    }
  }
  return { byTarget, byName }
}

let index
function declaration(target, lane) {
  index ??= declarations()
  const matches = index.byTarget.get(target)?.filter(t => t.lane === lane)
  return matches?.length === 1 ? matches[0] : undefined
}

export function rustTest(target, lane) {
  return Boolean(declaration(target, lane))
}

export function cargoResults(log) {
  const results = new Map()
  let binary
  for (const line of log.split(/\r?\n/)) {
    const header = /^\s*Running .+ \((.+)\)$/.exec(line)
    if (header) binary = basename(header[1].replaceAll('\\', '/')).replace(/-[\da-f]+(?:\.exe)?$/, '')
    if (line.startsWith('test result:')) binary = undefined
    const match = /^test ([\w:]+) \.\.\. (ok|FAILED|ignored)\b/.exec(line)
    if (!match) continue
    const [, name, result] = match
    if (!results.has(name)) results.set(name, [])
    results.get(name).push({ binary, result })
  }
  return (target, lane) => {
    const test = declaration(target, lane)
    if (!test) return undefined
    // Standalone libtest logs omit the Cargo header. Require unique ownership
    // across the workspace in that case, including tests outside the maps.
    const matches = (results.get(test.full) ?? []).filter(row => {
      if (lane && row.result === 'ignored') return false
      if (row.binary && row.binary !== test.binary) return false
      return index.byName.get(test.full).filter(b => !row.binary || row.binary === b).length === 1
    })
    if (matches.length !== 1) return undefined
    return { name: test.full, result: matches[0].result }
  }
}
