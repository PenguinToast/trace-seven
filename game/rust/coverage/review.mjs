import { existsSync, readFileSync, realpathSync } from 'node:fs'
import { isDeepStrictEqual } from 'node:util'
import { digest } from './source.mjs'
import { root } from './inventory.mjs'

// Assertions whose recorded TS expectation differs from the product rule.
// A pool pin still limits public card information, never resumed gameplay.
const currentRules = new Map([
  ['tests/engine/archivesQuick.test.ts:303', () => true],
  ['tests/engine/archivesOrder.test.ts:468', p => !p.manual],
  ['tests/engine/auditAssetModes.test.ts:188', () => true],
  ['tests/engine/auditOperationModes.test.ts:238', p => p.legacy === true],
  ['tests/engine/auditRigAlternatives.test.ts:400', () => true],
  ['tests/engine/auditAssetOptional.test.ts:981', () => true],
  ['tests/engine/auditAssetOptional.test.ts:985', () => true],
  ['tests/engine/auditAssetOptional.test.ts:1018', p => p.version === 6],
  ['tests/engine/auditRigTargets.test.ts:43', () => true],
  ['tests/engine/selectiveBreak.test.ts:165', p => p.archived],
])

// Locate an actual native test declaration, not a Rust helper or the subject
// print. Compilation and execution remain the job of the Cargo test workflow.
const native = new Map()
export function rustTest(target, lane) {
  const parsed = /^([\w-]+\/(?:src|tests)\/(?:[\w-]+\/)*[\w-]+\.rs)::(\w+)$/.exec(target)
  if (!parsed) return false
  const [, path, name] = parsed
  if (!native.has(path)) {
    const file = root + 'rust/' + path
    if (!existsSync(file) || realpathSync(file) !== file) return false
    const code = readFileSync(file, 'utf8')
    const regex = /^([ \t]*#\[(?:tokio::)?test(?:\([^\n]*\))?\](?:\s|\/\/[^\n]*|#\[[^\n]*?\])*)(?:pub(?:\(\w+\))?\s+)?(?:async\s+)?fn\s+(\w+)\s*\(/gm
    const tests = new Map()
    for (const match of code.matchAll(regex)) {
      const attrs = match[1]
      const isolated = (path.startsWith('server/src/') || path.startsWith('database/src/')) &&
        attrs.includes('#[ignore = "requires checkout-local PostgreSQL"]')
      const release = path.startsWith('assets/src/tests/') &&
        attrs.includes('#[ignore = "requires built browser and checkout media"]')
      if (attrs.includes('#[ignore') && !isolated && !release) continue
      const key = (isolated ? 'postgres:' : release ? 'browser:' : '') + match[2]
      tests.set(key, (tests.get(key) ?? 0) + 1)
    }
    native.set(path, tests)
  }
  return native.get(path).get((lane ? lane + ':' : '') + name) === 1
}

function locate(row, assertion) {
  const token = String(assertion)
  if (!/^(?:tests\/[\w./-]+\.ts:)?[1-9]\d*(?::[1-9]\d*)?$/.test(token)) return []
  const path = token.startsWith('tests/') ? token : row.ts.split(':')[0] + ':' + token
  return row.assertions.filter(a => a.at === path || a.at.slice(0, a.at.lastIndexOf(':')) === path)
}

export function signature(rows) {
  return { count: rows.length, digest: digest(JSON.stringify(rows.map(r => r.params))) }
}

// Dynamic registrations and branches within one assertion are distinct.
// Include each title, its precise trial path and every observed invocation.
export function registrationSignature(rows, assertion) {
  const records = rows.map(row => {
    const [check] = locate(row, assertion)
    return [row.title, row.params, check.at, check.digest, check.hits, check.steps]
  })
  return { registrations: true, count: records.length, digest: digest(JSON.stringify(records)) }
}

export function review(rows, mapping, origin, resolve = rustTest) {
  const claimed = new Set()
  const source = validate(rows, mapping, origin, resolve, claimed)
  for (const key of claimed) {
    key.mapping = origin
    if (mapping.change) key.change = mapping.change
    if (mapping.reason) key.reason = mapping.reason
    else key.rust = mapping.rust
  }
  return source
}

function validate(rows, mapping, origin, resolve, claimed) {
  const { ts, title, assertions, rust, reason, params, matrix, change, variants } = mapping
  const reject = detail => { throw Error(origin + ' ' + ts + ' ' + detail) }
  if (variants !== undefined) {
    if (!Array.isArray(variants) || !variants.length || title !== undefined || params !== undefined || matrix !== undefined)
      reject('list each variant with its own title and parameters')
    let source
    for (const [index, variant] of variants.entries()) {
      if (!variant || Object.keys(variant).some(key => !['title', 'params'].includes(key)))
        reject('variants support title and params only')
      const current = validate(rows, { ...mapping, variants: undefined, ...variant }, origin + '.' + (index + 1), resolve, claimed)
      if (source && current !== source) reject('group only variants of the same source')
      source = current
    }
    return source
  }
  const registrations = matrix?.registrations === true
  if (registrations) {
    if (title !== undefined || !rust) reject('a registration matrix requires native tests and includes the titles')
  } else if (typeof title !== 'string' || !title) reject('requires the registered title')
  const candidates = rows.filter(r => r.ts === ts && (registrations || r.title === title))
  if (!candidates.length) reject('registration or title changed')
  if (mapping.digest && mapping.digest !== candidates[0].digest) reject('source changed, review mapping again')
  if (rust && reason) reject('choose Rust tests or a reviewed reason')
  if (change !== undefined && (!rust || typeof change !== 'string' || !change.trim()))
    reject('document the intended migration and supply its Rust regression test')
  if (mapping.lane !== undefined && (!['postgres', 'browser'].includes(mapping.lane) || !rust))
    reject('separate execution lanes require matching native database or browser asset tests')
  if (Array.isArray(rust) && rust.length) {
    for (const target of rust) if (!resolve(target, mapping.lane)) reject('missing or ambiguous native #[test] ' + target)
  } else if (rust || !['incorrect', 'obsolete', 'frontend'].includes(reason?.kind) ||
    typeof reason.detail !== 'string' || !reason.detail.trim()) reject('missing Rust test or reviewed reason')
  if (!Array.isArray(assertions)) reject('list every checked assertion')
  const previous = claimed.size
  const claim = (row, key) => {
    if (key.at && currentRules.get(key.at.slice(0, key.at.lastIndexOf(':')))?.(row.params) && !change)
      reject('include change and Rust regression for resumed current rules at ' + key.at)
    if (key.mapping || claimed.has(key)) reject('duplicate review of ' + (key.at || row.ts))
    if (row.unresolved) {
      // The conditional inside Mirrormorph's turn loop never ran, even
      // in the negative deals. Preserve zero hits in the source record.
      // Require the stronger, whole-turn invariant on each concrete deal.
      const negative = row.unresolved === 'tests/ai/mirrormorph.test.ts:60:5' &&
        key.at === 'tests/ai/mirrormorph.test.ts:62:49' &&
        row.digest === '5adb26fc7d4ec7fa5dcbc8fa' && key.digest === 'c8de40f0ec46f510f85ed707' &&
        row.observed && key.hits === 0 && change && rust && params && !matrix
      if (!negative) reject('needs observation at ' + row.unresolved)
    }
    claimed.add(key)
  }
  if (matrix) {
    if (params || assertions.length !== 1) reject('a generated matrix pins a single assertion')
    const group = candidates.filter(row => locate(row, assertions[0]).length)
    if (registrations && group.some(row => !row.title || !row.observed || row.digest !== candidates[0].digest))
      reject('registration matrices require observed titles from a single test site')
    const expected = registrations ? registrationSignature(group, assertions[0]) : signature(group)
    if (!group.length || !isDeepStrictEqual(matrix, expected)) reject('review generated matrix ' + JSON.stringify(expected))
    for (const row of group) {
      const keys = locate(row, assertions[0])
      if (keys.length !== 1) reject('ambiguous matrix assertion')
      claim(row, keys[0])
    }
  } else {
    if (params !== undefined && (!Array.isArray(params) || !params.length)) reject('empty parameter list')
    for (const param of params ?? [{}]) {
      const selected = candidates.filter(r => isDeepStrictEqual(r.params, param) &&
        assertions.every(a => locate(r, a).length))
      if (selected.length !== 1) reject('missing or ambiguous parameter set ' + JSON.stringify(param))
      const row = selected[0]
      if (!assertions.length && !row.assertions.length) claim(row, row)
      for (const assertion of assertions) {
        const keys = locate(row, assertion)
        if (keys.length !== 1) reject('unknown or ambiguous assertion ' + assertion + ' for ' + JSON.stringify(param))
        claim(row, keys[0])
      }
    }
  }
  if (claimed.size === previous) reject('no checks selected')
  return candidates[0].digest
}
