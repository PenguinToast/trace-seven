/** Route and loadout lookahead. No real match or deal seed enters a decision.
 * The harness commits an option, plays the real job and then asks again. */
import { createHash } from 'node:crypto'
import { choose, type Memory } from '../ai.ts'
import { winProbability } from '../ai/simulation/models.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { corpIce, profile } from './corp.ts'
import { finale } from './expertData.ts'
import { equipmentFor, pinSpare, presets, runnerFor, validGear, validSideboard } from './kits.ts'
import { nextHeist, raid, type Central, type Heist, type Prep } from './model.ts'
import { corps, type CorpKey } from './plans.ts'
import { play } from './raidBench.ts'
import { scout } from './setup.ts'

export type Brief = Omit<Heist, 'corp'> & { corp?: CorpKey }
export function brief(h: Heist): Brief {
  // The attempt number in benchmarks is derived from the actual deal.
  // Preserve only the intro and the public Audit / response timetable.
  const { corp, attempt, ...publicMap } = h
  return { ...publicMap, attempt: attempt === 1 ? 1 : 4 + attempt % 4, ...(h.stage > 1 && { corp }) }
}

type World = { faction: CorpKey; seed: string }
const factions = Object.keys(corps) as CorpKey[]
export function scenarios(b: Brief, n: number) {
  const publicKey = JSON.stringify([b.runner, b.signature, b.stage, b.security, b.sites, b.dossier, b.scouts, b.intel])
  const hash = createHash('sha256').update(publicKey).digest('hex').slice(0, 16)
  const lanes = Object.keys(b.scouts ?? {}) as Central[]
  const worlds: World[] = []
  // Rejection sample exact reports (including a confirmed empty central).
  // Mark a decision unsupported if the budget cannot supply valid worlds.
  for (let i = 0; worlds.length < n && i < 12000; i++) {
    const faction = b.stage === 1 ? factions[(i + parseInt(hash.slice(0, 2), 16)) % factions.length] : b.corp
    if (!faction) break
    const seed = 'imagined/' + hash + '/' + i
    const p = profile(seed, faction)
    if ((b.dossier?.plan && p.plan !== b.dossier.plan) || (b.dossier?.ice && p.ice !== b.dossier.ice)) continue
    if (b.intel.length) {
      const possible = corpIce(createHash('sha256').update(seed).digest(), faction)
      if (!b.intel.every(id => possible.includes(id))) continue
    }
    if (lanes.length) {
      const deal = scout({ ...b, corp: faction }, seed, lanes)
      if (lanes.some(lane => deal[lane] !== b.scouts![lane])) continue
    }
    worlds.push({ faction, seed })
  }
  return worlds
}

export function legalKit(h: Heist) {
  if (!validGear(h.gear, h) || !validSideboard(h.sideboard, h)) throw Error('Illegal search kit')
  return { ...h, gear: equipmentFor(h).filter(id => h.gear!.includes(id)) }
}

type Option = { label: string; job: Heist['job']; sideboard: string[]; gear?: string[]; second?: Prep }
export function choices(b: Brief): Option[] {
  const out: Option[] = []
  function add(h: Heist, label: string, second?: Prep) {
    if (!validSideboard(h.sideboard, h) || (h.job === 'hq' && !validGear(h.gear, h))) return
    const entry = { job: h.job, sideboard: h.sideboard, gear: h.gear, second }
    if (!out.some(({ label: _, ...o }) => JSON.stringify(o) === JSON.stringify(entry))) out.push({ ...entry, label })
  }
  if (b.stage === 3) {
    const base = equip(b, true, false), [breaker, tool] = base.gear!
    add(base, 'adaptive')
    const decks = presets(b)
    const spare = runnerFor(b).breakers.find(id => id !== breaker && id !== tool)!
    add({ ...base, sideboard: decks.pressure, gear: [breaker, 'k2cp_turbine'] }, 'pressure')
    add({ ...base, sideboard: decks.denial, gear: [breaker, 'cacophony'] }, 'denial')
    add({ ...base, sideboard: decks.protection, gear: [breaker, 'dreamnet'] }, 'protection')
    add({ ...base, sideboard: decks.faction }, 'faction')
    add({ ...base, gear: [breaker, spare] }, 'second breaker')
    return out
  }
  const sites = b.sites!.filter(s => !s.result)
  const ordered = route({ ...b, sites }, true)
  // When revisiting a job selection, retain the originally planned second
  // job as the fallback. The actual debrief may justify a different route.
  const first = b.stage === 2 ? sites.find(s => s.job === b.job)! : ordered[0]
  for (const site of [first, ...sites.filter(s => s !== first)]) {
    const job = site.job
    const h = prepare({ ...b, job, first: b.stage === 1 ? job : b.first })
    const second = b.stage === 1 ? (ordered.find(s => s.job !== job) ?? sites.find(s => s.job !== job))!.job : undefined
    add(h, job, second)
    if (b.stage === 2) {
      const decks = presets(h)
      const alt = job === 'relay'
        ? pinSpare({ ...h, sideboard: decks.pressure }, runnerFor(h).breakers[1])
        : decks.pressure
      add({ ...h, sideboard: alt }, job + ' / alternate pin')
    }
  }
  return out
}

function commit(h: Heist, o: Option): Heist {
  const choice = { ...h, first: h.stage === 1 ? o.job as Prep : h.first, job: o.job, gear: o.gear, sideboard: o.sideboard }
  return choice.job === 'hq' ? legalKit(choice) : choice
}

function endOfJob(h: Heist, seed: string, second?: Prep) {
  const end = play(h, seed)
  if (end.reason === 'Flatline') return
  return nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, second)
}

// Use a known real result when a synthetic game ends early. Otherwise
// estimate from the next start-of-turn view, exactly where the net was fit.
function forecast(b: Brief, o: Option, w: World) {
  let h = commit({ ...b, corp: w.faction }, o)
  while (h.job !== 'hq') {
    const later = endOfJob(h, w.seed, o.second)
    if (!later) return 0
    h = later.job === 'hq' ? legalKit(equip(later, true, false)) : prepare(later)
  }
  const g = finale(h, w.seed)
  const mem: Record<'runner' | 'corp', Memory> = { runner: {}, corp: {} }
  for (let k = 0; !g.winner; k++) {
    if (k === 4000) throw Error('Stalled imagined finale')
    const s = g.actingSeat, v = g.project(s)
    if (s === 'runner' && v.active === s && v.phase === 'action' && v.turn >= 4) return winProbability(v)
    g.apply(s, choose(v, 2, mem[s]))
  }
  return Number(g.winner === 'runner')
}

export function decideMeta(b: Brief, n: number) {
  const opts = choices(b), worlds = scenarios(b, n)
  if (!opts.length) throw Error('No legal route')
  if (n < 1 || worlds.length < n || opts.length === 1) return { pick: opts[0], changed: false, samples: 0, scores: [] }
  const scores = opts.map(() => 0), support = opts.map(() => 0)
  for (const world of worlds) {
    const values = opts.map(o => forecast(b, o, world))
    values.forEach((v, j) => { scores[j] += v / n; support[j] += Number(v > values[0] + .005) })
  }
  let best = 0
  for (let j = 1; j < opts.length; j++) {
    if (support[j] >= n / 2 && scores[j] > scores[best] && scores[j] - scores[0] >= .055) best = j
  }
  return { pick: opts[best], changed: best !== 0, samples: worlds.length, scores }
}

export function strategic(map: Heist, seed: string, worlds: number) {
  let h = map
  const trace: { choice: string; changed: boolean; samples: number }[] = []
  while (true) {
    const d = decideMeta(brief(h), worlds)
    trace.push({ choice: d.pick.label, changed: d.changed, samples: d.samples })
    h = commit(h, d.pick)
    if (h.job === 'hq') return { ready: h, trace }
    const later = endOfJob(h, seed, d.pick.second)
    if (!later) return { ready: undefined, trace }
    h = later
  }
}
