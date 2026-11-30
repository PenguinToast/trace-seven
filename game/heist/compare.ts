/** Compare deck choices on paired, held-out deals from heist/bench.ts tactics. */
import { readFileSync } from 'node:fs'

type Deal = { seed: string; runner: string; plan: string; ice: string; wins: Map<string, number> }
const [training, validation] = process.argv.slice(2)
if (!training || !validation) throw Error('usage: heist/compare.ts train.csv test.csv')

const settings = new Set<string>()
const options = new Set<string>()
function read(file: string) {
  const deals = new Map<string, Deal>()
  for (const row of readFileSync(file, 'utf8').trim().split(/\r?\n/)) {
    if (row.startsWith('seed,runner,')) continue
    const [seed, runner, corp, , level, , plan, ice, tool, preset, won] = row.split(',')
    settings.add(corp + '/' + level)
    const d = deals.get(seed) ?? { seed, runner, plan, ice, wins: new Map<string, number>() }
    const key = tool + '/' + preset
    if (d.wins.has(key) || !['0', '1'].includes(won)) throw Error('Invalid or duplicate row for ' + seed)
    options.add(key)
    d.wins.set(key, Number(won))
    deals.set(seed, d)
  }
  return deals
}
const train = read(training), test = read(validation)
if (settings.size !== 1 || test.size < 2 || [...test.keys()].some(seed => train.has(seed)))
  throw Error('Use disjoint seed sets for one Corp and security level')
for (const d of [...train.values(), ...test.values()])
  if (d.wins.size !== options.size) throw Error('Unpaired options for ' + d.seed)

function fields(d: Deal) {
  return { fixed: '', runner: d.runner, ice: d.ice, plan: d.plan, runnerIce: d.runner + '/' + d.ice,
    runnerPlan: d.runner + '/' + d.plan, planIce: d.plan + '/' + d.ice, all: [d.runner, d.ice, d.plan].join('/') }
}
type Field = keyof ReturnType<typeof fields>
const groups = new Map<string, { count: number; wins: Map<string, number> }>()
for (const d of train.values()) for (const [group, key] of Object.entries(fields(d))) {
  const id = group + '/' + key
  const row = groups.get(id) ?? { count: 0, wins: new Map<string, number>() }
  row.count++
  for (const [opt, win] of d.wins) row.wins.set(opt, (row.wins.get(opt) ?? 0) + win)
  groups.set(id, row)
}

function evaluate(...by: Field[]) {
  return [...test.values()].map(d => {
    const keys = fields(d)
    const rows = by.map(f => groups.get(f + '/' + keys[f]))
    if (rows.some(row => !row)) throw Error('Unseen training group for ' + d.seed)
    let best = '', highest = -1
    for (const opt of options) {
      const score = rows.reduce((sum, row) => sum + row!.wins.get(opt)! / row!.count, 0)
      if (score > highest) { highest = score; best = opt }
    }
    return d.wins.get(best)!
  })
}

const sum = (a: number[]) => a.reduce((n, x) => n + x, 0)
const pct = (x: number) => (100 * x).toFixed(1)
const baseline = evaluate('runnerIce')
console.log('strategy,wins,deals,percent,deltaVsRunnerIce,lower95,upper95')
for (const f of ['fixed', 'runner', 'ice', 'runnerIce', 'plan', 'runnerPlan', 'planIce', 'all'] as const) {
  // Small three-way cells get equal weight with each of their three larger two-way groups.
  const wins = f === 'all' ? evaluate(f, 'runnerPlan', 'planIce', 'runnerIce') : evaluate(f)
  const diff = wins.map((win, i) => win - baseline[i])
  const delta = sum(diff) / test.size
  const error = 1.96 * Math.sqrt(sum(diff.map(x => (x - delta) ** 2)) / ((test.size - 1) * test.size))
  console.log([f, sum(wins), test.size, pct(sum(wins) / test.size), pct(delta), pct(delta - error), pct(delta + error)].join(','))
}
