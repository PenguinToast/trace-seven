/** Compare route decisions with identical raids, refit logic and play for any shared prefix. */
import { equip, prepare } from './campaignBench.ts'
import { cards } from '../catalog.ts'
import { nextHeist, raid, validSecurity, type Heist, type Site } from './model.ts'
import type { IceClass } from './plans.ts'
import { plan, play } from './raidBench.ts'
import { nextChoices } from './routes.ts'

// Frozen public-offer baseline from the edition 17 ferry-pilot study.
// Pairs are outer / last job. No Runner, Corp, grid or scouting features.
const weights: Record<string, [number, number]> = {
  audit: [-186, -134], evidence: [37, 180], exchange: [-107, -143],
  lab: [204, 230], relay: [-186, -312], vault: [-35, -55],
  warehouse: [273, 235],
  chisel: [44, 12], conduit: [-166, -93], docklands_pass: [296, 73],
  jeitinho: [-255, 38], pichacao: [-105, 160], swift: [-177, -358],
  tsakhia_bankhar_gantulga: [407, 143], wake_implant_v2a_jrj: [-43, 25],
  backup: [52, -214], express: [79, -5], index: [158, 208],
  perimeter: [-265, 94], probe: [41, -89], salvage: [-105, -392],
  slipstream: [60, -61], switchboard: [75, 234], voltage: [157, 210],
  workbench: [-66, 14],
}
function score(s: Site, last: 0 | 1) {
  return weights[s.audit ? 'audit' : s.job][last] + weights[s.loot][last] +
    (s.audit && !last ? 0 : weights[s.system][last])
}

function trial(prefix: string, i: number, level: Heist['security']) {
  const { h, seed } = plan(prefix, i, level)
  const paths = h.sites!.slice(0, 2).flatMap(first => {
    const start = { ...h, first: first.job, job: first.job }
    return nextChoices(start).flatMap((second, cross) =>
      nextChoices(nextHeist(start, undefined, undefined, second.job)).map(third => ({
        first, second, third, cross, value: score(first, 0) + score(second, 0) + score(third, 1),
      })))
  }).sort((a, b) => b.value - a.value)
  const fixed = paths[0]
  const options = paths.filter(p => p.first === fixed.first)
  const direct = options.filter(p => !p.cross)
  const cache = new Map<string, ReturnType<typeof play>>()
  function run(h: Heist) {
    const key = h.sites!.filter(s => s.result || s.job === h.job).map(s => s.job).join('/') + '/' + h.stage
    if (!cache.has(key)) cache.set(key, play(h.job === 'hq' ? equip(h, true, false) : prepare(h), seed))
    return cache.get(key)!
  }
  function advance(end: ReturnType<typeof play>, site?: Site) {
    return nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined, undefined, site?.job)
  }
  const first = run({ ...h, job: fixed.first.job, first: fixed.first.job })
  const through = (p: typeof fixed) => run(advance(first, p.second))
  const early = first.reason === 'Flatline' ? undefined : first.heist.dossier?.ice
  // Without an early report, keep the crossing unless the public offers
  // strongly favor crossing now. Only that actual middle raid can inform us.
  const wait = first.reason !== 'Flatline' && !early && direct[0].value + 400 >= fixed.value
  const middle = wait ? through(direct[0]) : undefined
  const late = middle?.reason !== 'Flatline' ? middle?.heist.dossier?.ice : undefined
  const pool = wait ? direct : options
  const ice = early ?? late
  const known = Object.values((middle ?? first).heist.scouts ?? {})
  function choose(report?: IceClass, guards = false) {
    const match = pool.find(p => p.third.grid === report)
    if (match || !guards) return match ?? pool[0]
    const value = (p: typeof fixed) => p.value + 1000 *
      known.filter(id => id && cards[id].subtypes.includes(p.third.grid!)).length
    return pool.reduce((best, p) => value(p) > value(best) ? p : best)
  }
  function win(p: typeof fixed) {
    if (first.reason === 'Flatline') return false
    const second = through(p)
    if (second.reason === 'Flatline') return false
    const third = run(advance(second, p.third))
    return third.reason !== 'Flatline' && run(advance(third)).winner === 'runner'
  }
  const adaptive = choose(ice)
  return { seed, runner: h.runner, early, late, changed: adaptive !== fixed, crossed: !!adaptive.cross,
    unmatched: !pool.some(p => p.third.grid === ice), guards: win(choose(ice, true)),
    adaptive: win(adaptive), fixed: win(fixed), wait: win(choose()),
    barrier: win(choose('barrier')), gate: win(choose('code gate')), sentry: win(choose('sentry')),
    shuffled: (report?: IceClass) => win(choose(report)) }
}

const [prefix, n, tier, start = '0'] = process.argv.slice(2)
const count = Number(n), level = Number(tier), offset = Number(start)
if (!prefix || !Number.isSafeInteger(count) || count < 1 || !validSecurity(level) || !Number.isSafeInteger(offset) || offset < 0)
  throw Error('Usage: node heist/routeBench.ts prefix count security [offset]')
// Rotate actual reports within the decision that earned them. Keep missing
// reports missing. Only the navigator receives the substitute report.
const rows = Array.from({ length: count }, (_, j) => trial(prefix, offset + j, level))
const early = rows.flatMap(r => r.early ?? []), late = rows.flatMap(r => r.late ?? [])
let a = 0, b = 0
for (const { shuffled, ...row } of rows) {
  const report = row.early ? early[++a % early.length] : row.late ? late[++b % late.length] : undefined
  console.log(JSON.stringify({ ...row, shuffled: shuffled(report) }))
}
