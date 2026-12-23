import { serverCases } from './server.mjs'
import { recovery, registrations } from './recovery.mjs'
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { digest, source } from './source.mjs'

// A change to loop instrumentation can change a trace without changing
// the test module itself. Bind both the planner and the worker.
const collector = digest(['source.mjs', 'observe.mjs'].map(file =>
  readFileSync(new URL(file, import.meta.url), 'utf8')).join('\n'))

export const root = fileURLToPath(new URL('../../', import.meta.url))
export const folder = root + 'rust/target/test-coverage/'
export const maps = root + 'rust/coverage/maps/'
export const mapFiles = readdirSync(maps).filter(f => f.endsWith('.json')).sort()
export const isolated = ['engine', 'rulings', 'matches', 'ai', 'heist', 'story', 'puzzles', 'ui']
// Suite paths are explicit because server and media tests own local sockets.
const standalone = new Set(['formatHistory', 'formats', 'historyLegality', 'rebootLegality',
  'server/puzzleTurnHistory', 'server/historicalPrints', 'server/obligations', 'server/legacyFlags']
  .map(name => 'tests/' + name + '.test.ts'))
export const safeSuite = file => standalone.has(file) || isolated.some(dir => file.startsWith('tests/' + dir + '/'))
export function mappedSuites() {
  return new Set(mapFiles.flatMap(name => JSON.parse(readFileSync(maps + name)).map(m => m.ts.split(':')[0]))
    .filter(safeSuite))
}
export const files = readdirSync(root + 'tests', { recursive: true })
  .filter(name => name.endsWith('.ts')).sort().map(name => 'tests/' + name)

// Keep the individual suites here until their whole family is migrated.
const requiredEngine = new Set([
  'achievements',
  'approachPass',
  'archivesPlan',
  'archivesPrivacy',
  'affordableCorpInstalls',
  'cardPool',
  'cardStats',
  'cascades',
  'choices',
  'conditionOrder',
  'corpOrder',
  'counterBreakFees',
  'groupPick',
  'movementChoice',
  'playerStats',
  'rewind',
  'runnerOrder',
  'programInstall',
])

// Choose suites from reference sources, independent of their mappings.
// A newly added registration in any of these families must fail closed.
export function required(file) {
  if (!file.endsWith('.test.ts')) return false
  if (file.split('/').length === 2) return true
  if (file.startsWith('tests/matches/')) return true
  if (!file.startsWith('tests/engine/')) return false
  const name = file.slice('tests/engine/'.length, -'.test.ts'.length)
  return /^(audit|outcomes|amount)/.test(name) ||
    /(Audit|CardOutcomes|Amounts)$/.test(name) || requiredEngine.has(name)
}

export function inventory({ prepare, select, observed }) {
  const exports = new Map(), hashes = new Map(), checks = new Map()
  const dispatchers = new Set()
  const suites = [], problems = []
  // The browser registers replay and live-message tests for each locale.
  const locales = 'ui/i18n/messages.ts'
  exports.set(locales, source(locales, readFileSync(root + locales, 'utf8')).exports)
  for (const file of files) {
    const suite = file.endsWith('.test.ts')
    if (suite && !prepare && !select(file)) continue
    const code = readFileSync(root + file, 'utf8')
    const result = source(file, code, exports)
    if (file === recovery) registrations(code, result.sites, JSON.parse(readFileSync(root + 'tests/recovery/cases.json')))
    else if (suite && (file.startsWith('tests/server/') || file === 'tests/media/files.test.ts') && !safeSuite(file))
      serverCases(file, code, result.sites)
    hashes.set(file, result.plan.hash)
    for (const at of result.dispatchers) dispatchers.add(at)
    exports.set(file, result.exports)
    for (const [at, check] of result.checks) checks.set(at, check)
    if (prepare) {
      const plan = folder + 'plans/' + file + '.json'
      mkdirSync(dirname(plan), { recursive: true })
      mkdirSync(dirname(folder + 'runs/' + file), { recursive: true })
      writeFileSync(plan, JSON.stringify({ ...result.plan, collector }))
    }
    if (suite && select(file)) suites.push([file, result.sites])
  }
  const scenarios = []
  for (const [file, sites] of suites) {
    const path = folder + 'runs/' + file + '.json'
    let runs = []
    const traceRequired = observed === true ? safeSuite(file) : observed?.has?.(file)
    if (traceRequired && existsSync(path)) {
      const trace = JSON.parse(readFileSync(path))
      const stale = Object.entries(trace.hashes).find(([file, hash]) => hashes.get(file) !== hash)
      if (trace.collector !== collector) problems.push(file + ' stale collector, rerun collect.mjs')
      else if (stale) problems.push(file + ' stale observation of ' + stale[0])
      else runs = trace.runs
    } else if (traceRequired) problems.push(file + ' has no observation')
    if (!sites.length) problems.push(file + ' has no identified registrations')
    for (const site of sites) if (select(file, site.ts))
      for (const scenario of matrix(site, checks, runs.filter(r => r.at === site.registration), dispatchers))
        scenarios.push(scenario)
  }
  return { scenarios, problems }
}

const pathKey = path => JSON.stringify(path.map(([site, index]) => [site, index]))
function matrix(site, checks, runs, dispatchers) {
  const cases = []
  const executed = new Set(runs.flatMap(run => run.hits.map(([at]) => at)))
  function add(test, run) {
    const title = run?.title ?? test.title
    const rows = new Map()
    const addRow = (params, at, path, hit, unresolved) => {
      const key = JSON.stringify([params, pathKey(path), unresolved || null])
      if (!rows.has(key)) rows.set(key, { ts: site.ts, title, digest: site.digest,
        ...(title ? {} : { expression: site.title }), params: { ...test.params, ...params }, assertions: [],
        ...(run ? { observed: true } : {}), ...(unresolved ? { unresolved } : {}) })
      const row = rows.get(key)
      if (!at) return
      const check = checks.get(at)
      if (!check) throw Error('Unknown assertion ' + at)
      row.assertions.push({ ...check, ...(run ? { hits: hit?.count ?? 0 } : {}),
        ...(hit?.steps ? { steps: hit.steps } : {}) })
    }
    const hits = new Map()
    for (const [at, trace, count] of run?.hits ?? []) {
      const path = trace.filter(([site]) => !dispatchers.has(site))
      const key = pathKey(path)
      const hit = hits.get(at + key) ?? { at, path, count: 0, key }
      hit.count += count
      if (path.length !== trace.length) {
        const atStep = trace.filter(([site]) => dispatchers.has(site))
        ;(hit.steps ??= []).push({ path: atStep, count })
      }
      hits.set(at + key, hit)
    }
    const known = new Map()
    for (const a of test.assertions) {
      const key = pathKey(a.path)
      if (a.path.length) known.set(key, a.params)
      const hit = !a.unresolved && hits.get(a.at + key)
      // A shared callback can assert damage only on rows that deal damage.
      // Associate it with the observed cases, and retain a gap if a source
      // assertion was never reached in any case.
      if (!hit && run && executed.has(a.at)) continue
      addRow(a.params, a.at, a.path, hit, a.unresolved || (!run && test.unresolved))
      if (hit) hits.delete(a.at + key)
    }
    // Capture indirect assertions (including imported fixture helpers) and
    // dynamically generated cases. Unobserved source assertions stay open.
    for (const h of hits.values()) {
      const params = known.get(h.key) ?? Object.fromEntries(h.path.map(([at, i, id]) =>
        ['@' + at, id ? { index: i, key: id } : i]))
      addRow(params, h.at, h.path, h)
    }
    if (!rows.size) addRow({}, null, [], 0, !run && test.unresolved)
    for (const row of rows.values()) cases.push(row)
  }
  const dynamic = site.scenarios.find(s => s.title == null || s.unresolved)
  if (dynamic && runs.length) {
    // A dynamic title expression can be shared by many registrations.
    // Use the recorded titles, never invent one unexpanded test per title.
    for (const [index, run] of runs.entries())
      add(site.scenarios.length === runs.length ? site.scenarios[index] : dynamic, run)
  } else for (const test of site.scenarios)
    add(test, runs.find(r => r.title === test.title))
  return cases
}
