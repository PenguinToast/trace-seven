import { registerHooks } from 'node:module'
import { readdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cards } from '../../catalog.ts'
import { instrument } from './constructedRules.mjs'
import { report, readReport } from './constructedReport.mjs'
import { cases, after, cleanup } from './constructedCases.mjs'

const mode = ['--write', '--check'].find(m => m === process.argv[2])
const recorded = mode === '--check' ? readReport() : undefined
if (mode && (process.argv.length > 3 || process.env.NR_SUITES)) throw Error('Report requires all cases and card types')
const type = mode ? undefined : process.argv[2]?.split(',')
const dest = process.argv[3]
const filter = process.argv[4] && new RegExp(process.argv[4])
let hits, omitted, detected
const inventory = instrument(k => {
  if (omitted === k) {
    detected = true
    return true
  }
  hits?.add(k)
  return false
})
const targets = [...inventory].sort().filter(k => {
  const c = cards[k.split('/')[0]]
  return (!type || type.includes('all') || type.includes(c.type)) && (!filter || filter.test(k))
})
const candidates = new Map(targets.map(k => [k, []]))
const suites = ['engine', 'rulings']
  .flatMap(dir =>
    readdirSync('tests/' + dir)
      .filter(p => p.endsWith('.test.ts'))
      .map(p => 'tests/' + dir + '/' + p),
  )
  .sort()
registerHooks({
  resolve(name, ctx, next) {
    if (name === 'node:test')
      return { shortCircuit: true, url: new URL('./constructedCases.mjs', import.meta.url).href }
    return next(name, ctx)
  },
})
for (const file of suites) {
  if (process.env.NR_SUITES && !new RegExp(process.env.NR_SUITES).test(file)) continue
  const start = cases.length
  await import(pathToFileURL(resolve(file)).href)
  for (const t of cases.slice(start)) t.file = file
}
async function run(t) {
  try {
    await t.fn({ after, diagnostic() {} })
  } catch (e) {
    return e
  } finally {
    for (const fn of cleanup.splice(0).reverse()) await fn()
  }
}
let failed = 0
for (const t of cases) {
  hits = new Set()
  const error = await run(t)
  if (error) {
    if (failed++ < 15) console.error('baseline', t.file, t.name, String(error).slice(0, 160))
    continue
  }
  t.cost = hits.size
  t.source = t.fn.toString()
  for (const k of hits) candidates.get(k)?.push(t)
}
hits = undefined
console.error(targets.length, 'targets,', cases.length, 'cases,', failed, 'baseline failures')
const result = {}
for (const [k, ts] of candidates) result[k] = { status: ts.length ? 'pending' : 'unreached' }
function save() {
  if (dest) writeFileSync(dest, JSON.stringify(result, null, 2) + '\n')
}
save()
let total = 0
for (const [k, ts] of candidates) {
  const id = k.split('/')[0]
  const witness = recorded?.get(k)
  let trials
  if (recorded) trials = ts.filter(t => t.file === witness?.file && t.name === witness.name)
  else {
    for (const t of ts) t.rank = (t.name.includes(id) ? -20000 : t.source.includes(id) ? -10000 : 0) + t.cost
    trials = ts.sort((a, b) => a.rank - b.rank)
  }
  for (const t of trials) {
    omitted = k
    detected = false
    const e = await run(t)
    omitted = undefined
    if (detected && e?.code === 'ERR_ASSERTION' && !/^(Stalled|Timed out)/i.test(e.message) && !(await run(t))) {
      result[k] = { status: 'asserted', file: t.file, name: t.name }
      break
    }
    if (result[k].status === 'pending') result[k] = { status: e ? 'incidental' : 'survived' }
  }
  if (++total % 250 === 0) {
    save()
    console.error(total)
  }
}
save()
const ok = Object.values(result).filter(row => row.status === 'asserted').length
console.error(ok + '/' + targets.length + ' asserted')
if (!targets.length || ok !== targets.length || failed) {
  if (mode) for (const [k, v] of Object.entries(result)) if (v.status !== 'asserted') console.error(k, v.status)
  process.exitCode = 1
} else if (mode) report(mode, result)
if (!dest && !mode) console.log(JSON.stringify(result))
