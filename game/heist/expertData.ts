/** Emit independent synthetic games. Group splits by deal, never by frame.
 * Hidden state supplies labels here only. No hidden inputs reach a policy. */
import { choose, type Memory } from '../ai.ts'
import { features, readiness, behavior, location, snapshot, type History } from '../ai/simulation/features.ts'
import { Match } from '../engine.ts'
import { cards } from '../catalog.ts'
import { constructedPairs, library, sparringPool } from '../lists.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { plan, play } from './raidBench.ts'
import { heistDeal } from './setup.ts'
import { equipmentFor, presets } from './kits.ts'
import { nextHeist, raid, type Heist, type Security } from './model.ts'

export function prepared(map: Heist, seed: string, varied = false) {
  const [a, b] = route(map, !varied)
  let h: Heist = { ...map, job: a.job, first: a.job }
  while (h.job !== 'hq') {
    const end = play(prepare(h), seed)
    if (end.reason === 'Flatline') return
    h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
  }
  const ready = equip(h, !varied, false)
  if (varied) ready.sideboard = presets(ready).faction
  ready.gear = equipmentFor(ready).filter(id => ready.gear!.includes(id))
  return ready
}

export function finale(h: Heist, seed: string) {
  const { corp, runner, setup } = heistDeal(h, seed)
  return new Match(seed + '/hq', corp, runner, { heist: h, setup })
}

export function spar(prefix: string, i: number, family: string) {
  const pool = sparringPool(family), pairs = constructedPairs(pool)
  const [c, r] = pairs[i % pairs.length]
  return new Match(prefix + '/' + family + '/' + i, library[c], library[r])
}

function collect(g: Match, group: string, kind: string, readyOnly: boolean) {
  const mem: Record<'runner' | 'corp', Memory> = { runner: {}, corp: {} }
  const rows: Record<string, number[][]> = { runner: [], corp: [], remote: [], hq: [] }
  let prev: History | undefined
  const first = { runner: -1, corp: -1 }
  for (let i = 0; !g.winner; i++) {
    if (i >= 4000) throw Error('Stall on ' + group)
    const side = g.actingSeat, v = g.project(side)
    if ((!readyOnly || side === 'runner') && v.active === side && v.phase === 'action' && first[side] !== v.turn) {
      first[side] = v.turn
      rows[side].push(readyOnly ? [...features(v), ...readiness(v)] : features(v))
      if (!readyOnly && side === 'runner') {
        const agenda = (id: string) => cards[id].type === 'agenda'
        if (v.corp.hand.length)
          rows.hq.push([+g.corp.hand.some(f => agenda(f.id)), ...behavior(v, prev)])
        for (const s of v.servers) {
          if (!s.id.startsWith('remote') || !s.root.some(f => !f.id)) continue
          const hidden = new Set(s.root.filter(f => !f.id).map(f => f.uid))
          const truth = g.servers.find(t => t.id === s.id)!.root.some(p => hidden.has(p.uid) && agenda(p.id))
          rows.remote.push([+truth, ...location(v, s, prev)])
        }
        prev = snapshot(v, prev)
      }
    }
    g.apply(side, choose(v, 2, mem[side]))
  }
  console.log(JSON.stringify({ group, kind, win: g.winner, rows }))
}

if (process.argv[1]?.endsWith('/expertData.ts')) {
  const [prefix, n, off = '0', mode] = process.argv.slice(2)
  const readyOnly = mode === '--ready-only'
  if ((mode && !readyOnly) || !prefix || !Number.isSafeInteger(+n) || +n <= 0 || !Number.isSafeInteger(+off) || +off < 0)
    throw Error('Usage: expertData.ts prefix count [offset [--ready-only]]')
  for (let i = +off; i < +n + +off; i++) {
    const { h: map, seed } = plan(prefix, i, 1)
    for (const tier of [1, 4] as Security[]) {
      const ready = prepared({ ...map, security: tier }, seed, Math.floor(i / 12) % 4 === 3)
      if (ready) collect(finale(ready, seed), seed, 'heist' + tier, readyOnly)
    }
    if (i % 2 === 0) for (const family of ['faction', 'advanced'])
      collect(spar(prefix, Math.floor(i / 2), family), seed, family, readyOnly)
  }
}
