/** Compare route decisions with identical raids, refit logic and play for any shared prefix. */
import { equip, paths, prepare } from './campaignBench.ts'
import { nextHeist, raid, validSecurity, type Heist, type Site } from './model.ts'
import type { IceClass } from './plans.ts'
import { plan, play } from './raidBench.ts'
import { district, districts, finalSites } from './routes.ts'

// Original job, loot and system values from the edition 17 ferry-pilot study.
// Pairs are outer / last job. No Runner, Corp, grid or scouting features.
const weights: Record<string, [number, number]> = {
  audit: [-186, -134], evidence: [37, 180], exchange: [-107, -143],
  lab: [204, 230], relay: [-186, -312], vault: [-35, -55],
  warehouse: [273, 235],
  // New jobs start close to average, discounted for the third breach on Skyhook.
  switchyard: [0, 0], skyhook: [-80, 0], sluice: [0, -80],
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
  const map = district(h)
  const options = paths(h).map(([first, second, third]) => ({
    first, second, third, value: score(first, 0) + score(second, 0) + score(third, 1),
    skipped: finalSites({ ...h, job: second.job }).find(s => s.job !== third.job)!,
  })).sort((a, b) => b.value - a.value)
  const cache = new Map<string, ReturnType<typeof play>>()
  function run(h: Heist) {
    const key = h.sites!.filter(s => s.result || s.job === h.job).map(s => s.job).join('/') + '/' + h.stage
    if (!cache.has(key)) cache.set(key, play(h.job === 'hq' ? equip(h, true, false) : prepare(h), seed))
    return cache.get(key)!
  }
  function advance(end: ReturnType<typeof play>, site?: Site) {
    return nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined, undefined, site?.job)
  }
  type Path = typeof options[number]
  const enter = (p: Path) => run({ ...h, job: p.first.job, first: p.first.job })
  function navigate(routes: Path[]) {
    const fixed = routes[0]
    const starts = routes.filter(p => p.first === fixed.first)
    const flexible = starts.find(p => starts.some(q => q.second === p.second && q.third !== p.third))
    const first = enter(fixed)
    const early = first.winCondition === 'flatline' ? undefined : first.heist.dossier?.ice
    // Commit to the middle job before playing it. A later report can change
    // only the final destination, even in a district with several forks.
    const delay = !early && flexible && flexible.value + 400 >= fixed.value
    const selected = delay ? flexible : fixed
    const pool = early ? starts : starts.filter(p => p.second === selected.second)
    const middle = !early && first.winCondition !== 'flatline' ? run(advance(first, selected.second)) : undefined
    const late = middle?.winCondition !== 'flatline' ? middle?.heist.dossier?.ice : undefined
    const ice = early ?? late
    function choose(report?: IceClass) {
      // A Floodplain route can take the far feed offline even if the
      // chosen landmark policy cannot reach it.
      if (report) return pool.find(p => p.third.grid === report) ??
        pool.find(p => p.skipped.grid !== report) ?? pool[0]
      return pool[0]
    }
    return { early, late, choose, adaptive: choose(ice), unmatched: !pool.some(p => p.third.grid === ice) }
  }
  function win(p: Path) {
    const opening = enter(p)
    if (opening.winCondition === 'flatline') return false
    const second = run(advance(opening, p.second))
    if (second.winCondition === 'flatline') return false
    const third = run(advance(second, p.third))
    return third.winCondition !== 'flatline' && run(advance(third)).winner === 'runner'
  }
  const { early, late, choose, adaptive, unmatched } = navigate(options)
  const via = (p: Path) => [p.first, p.second, p.third].some(s => s.job === districts[map].landmark)
  const landmark = options.filter(via)
  const around = options.filter(p => !via(p))
  return { seed, map, runner: h.runner, early, late, changed: adaptive !== options[0],
    via: via(adaptive), reroutedMiddle: adaptive.second !== options[0].second,
    special: landmark.length ? win(navigate(landmark).adaptive) : undefined,
    around: win(navigate(around).adaptive), unmatched,
    adaptive: win(adaptive), fixed: win(options[0]), wait: win(choose()),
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
for (const map of Object.keys(districts)) {
  const group = rows.filter(r => r.map === map)
  const early = group.flatMap(r => r.early ?? []), late = group.flatMap(r => r.late ?? [])
  let a = 0, b = 0
  for (const { shuffled, ...row } of group) {
    const report = row.early ? early[++a % early.length] : row.late ? late[++b % late.length] : undefined
    console.log(JSON.stringify({ ...row, shuffled: shuffled(report) }))
  }
}
