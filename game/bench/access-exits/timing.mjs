// Save identical seat inputs before timing. No seat projection, cloning
// or move application is charged to a pilot's decision time.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync, gzipSync } from 'node:zlib'

const [mode, cache, ...dirs] = process.argv.slice(2)
const lines = file => gunzipSync(readFileSync(file)).toString().trim().split(/\r?\n/)
const pilot = async dir => (await import(resolve(dir, 'ai.ts'))).decide
const spaced = (xs, n) => xs.length <= n ? xs :
  Array.from({ length: n }, (_, i) => xs[Math.floor((i + 0.5) * xs.length / n)])

if (mode === 'collect') {
  assert.equal(dirs.length, 2, 'collect menus.gz ENGINE ORIGINAL')
  const [engine, original] = dirs
  const { skirmish } = await import(resolve(engine, 'bench/skirmish.ts'))
  const corp = await pilot(engine), previous = await pilot(original)
  const path = resolve(import.meta.dir, '../sequences')
  const deals = lines(resolve(path, 'deals.jsonl.gz')).map(JSON.parse)
  const [fields, ...csv] = lines(resolve(path, 'results.csv.gz')).map(s => s.split(','))
  const index = fields.indexOf('actualFirstJack')
  const eligible = new Set(csv.filter(r => r[1] === 'after' && +r[index]).map(r => r[2]))
  const varied = new Set([false, true].flatMap(reboot => spaced(
    deals.filter(d => d.seed.startsWith('multirun-proof-') === reboot), 12)))
  const rows = [], done = Error('Menu collected')
  for (const deal of deals) {
    if (!varied.has(deal) && !eligible.has(deal.seed)) continue
    const menus = []
    let exit
    const runner = (...args) => {
      const [v] = args
      const collect = varied.has(deal) && ['action', 'movement', 'start-window'].includes(v.phase)
      const inspect = !exit && v.phase === 'movement' && v.run && v.actions.some(a => a.kind === 'continue')
      const input = collect || inspect ? structuredClone(args) : null
      const choice = previous(...args)
      if (collect) menus.push(input)
      if (inspect && choice.action.kind === 'jack-out' && choice.itinerary?.visits > 1 &&
          choice.itinerary.goals.some(g => g !== v.run.server)) {
        exit = input
        if (!varied.has(deal)) throw done
      }
      return choice
    }
    try { skirmish(deal.seed, deal, { corp, runner }, 'hard', false) }
    catch (err) { if (err.cause !== done) throw err }
    if (exit) rows.push(['exit', deal.seed, exit])
    for (const menu of spaced(menus, 40)) rows.push(['varied', deal.seed, menu])
  }
  assert.equal(rows.filter(r => r[0] === 'exit').length, 101)
  writeFileSync(cache, gzipSync(rows.map(r => JSON.stringify(r)).join('\n')))
} else {
  assert(mode === 'time' && dirs.length === 3, 'time menus.gz ORIGINAL FIRST SECOND')
  const pilots = []
  for (const dir of dirs) pilots.push(await pilot(dir))
  const sample = lines(cache).map(line => ({ row: JSON.parse(line), keys: [], times: [[], [], []] }))
  const ms = ({ user, system }) => (user + system) / 1000
  // Rotate which pilot goes first at every menu, and reverse the menu
  // order every other pass. The first pass warms all three pilots.
  for (let pass = -1; pass < 3; pass++) {
    for (let j = 0; j < sample.length; j++) {
      const i = pass % 2 ? sample.length - 1 - j : j
      const { row, keys, times } = sample[i]
      for (let k = 0; k < 3; k++) {
        const arm = (i + pass + k + 3) % 3, decide = pilots[arm]
        const args = structuredClone(row[2])
        const cpu = process.cpuUsage(), thread = process.threadCpuUsage(), start = performance.now()
        const pick = decide(...args)
        const wall = performance.now() - start
        const active = process.threadCpuUsage(thread), all = process.cpuUsage(cpu)
        if (pass < 0) keys[arm] = pick.action.key
        else {
          assert.equal(pick.action.key, keys[arm])
          times[arm].push([wall, ms(active), ms(all)])
        }
      }
    }
  }
  const sorted = xs => xs.sort((a, b) => a - b)
  for (const group of ['varied', 'exit']) for (const [arm, dir] of dirs.entries()) {
    const rows = sample.filter(r => r.row[0] === group)
    for (const [col, name] of ['wall', 'thread', 'process'].entries()) {
      const xs = sorted(rows.map(r => sorted(r.times[arm].map(t => t[col]))[1]))
      const q = p => Number(xs[Math.ceil(xs.length * p) - 1].toFixed(2))
      console.log(JSON.stringify({ group, dir, name, n: xs.length, median: q(0.5), p95: q(0.95), max: q(1) }))
    }
  }
}
