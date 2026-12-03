/** Controlled one-card swaps on real heist deals. No production shuffle changes. */
import assert from 'node:assert/strict'
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import type { Side } from '../types.ts'
import { prepare, route } from './campaignBench.ts'
import { prepared } from './expertData.ts'
import { alternateFor, equipmentFor, pinSpare, presets, runnerFor, sideboardFor, validGear, validSideboard } from './kits.ts'
import { heistLevel, nextHeist, raid, type Heist } from './model.ts'
import { plan, play } from './raidBench.ts'
import { heistDeal } from './setup.ts'

function run(h: Heist, seed: string, base: string, card: string, free: boolean) {
  assert.ok(validSideboard(h.sideboard, h))
  if (h.job === 'hq') assert.ok(validGear(h.gear, h))
  const { corp, runner, setup } = heistDeal(h, seed)
  assert.ok((free ? setup.rig : setup.runner?.hand)?.includes(card))

  // Match sorts by ID before shuffling. Use the original ID as this slot's
  // sort key, and pin the first of any duplicate copies on both sides.
  let initial = true
  const key = (id: string) => id === card ? base : id
  class Paired extends Match {
    override shuffle(side: Side) {
      if (side !== 'runner' || !initial) return super.shuffle(side)
      initial = false
      const deck = this.runner.deck
      deck.sort((a, b) => key(a.id) < key(b.id) ? -1 : key(a.id) > key(b.id) ? 1 : 0)
      super.shuffle(side)
      const first = deck.findIndex(p => key(p.id) === base)
      const target = deck.findIndex(p => p.id === card)
      if (first !== target) [deck[first], deck[target]] = [deck[target], deck[first]]
    }
  }
  const g = new Paired(seed + '/' + h.job, corp, runner, { heist: h, setup })
  const opening = [g.runner.hand, g.runner.deck, g.rig, g.corp.hand, g.corp.deck].map(zone => zone.map(p => key(p.id)))
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  let installed = free
  for (let i = 0; !g.winner; i++) {
    if (i >= 4000) throw Error('Stall on ' + seed)
    const s = g.actingSeat
    g.apply(s, choose(g.project(s), s === 'corp' ? heistLevel(h) : 2, memory[s]))
    installed ||= g.rig.some(p => p.id === card)
  }
  return { opening, win: Number(g.winner === 'runner'), installed: Number(installed) }
}

function secondRaid(map: Heist, seed: string) {
  const [a, b] = route(map, true)
  const first = { ...map, first: a.job, job: a.job }
  const end = play(prepare(first), seed)
  if (end.winCondition === 'flatline') return
  const h = nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined, undefined, b.job)
  return { ...h, sideboard: presets(h).pressure }
}

const [phase, prefix, count, offset = '0'] = process.argv.slice(2)
if (!['raid', 'finale'].includes(phase) || !prefix || !Number.isSafeInteger(+count) || +count < 1 ||
    !Number.isSafeInteger(+offset) || +offset < 0)
  throw Error('Usage: breakerBench.ts raid|finale prefix count [offset]')

console.log('seed,security,runner,corp,job,scouted,slot,starter,alternate,starterWin,alternateWin,starterInstalled,alternateInstalled')
for (let i = +offset; i < +offset + +count; i++) {
  const level = Math.floor(i / 12) % 2 ? 4 : 1
  const { h: map, seed } = plan(prefix, i, level)
  const ready = phase === 'raid' ? secondRaid(map, seed) : prepared(map, seed)
  if (!ready) continue
  const kit = runnerFor(ready)
  const ordered = (...ids: string[]) => equipmentFor(ready).filter(k => ids.includes(k))
  for (const base of kit.breakers) {
    const alt = alternateFor(ready, base)
    if (!alt) continue
    for (const free of phase === 'raid' ? [false] : [true, false]) {
      const loadout = (id: string) => {
        const sideboard = free ? sideboardFor(ready) : pinSpare(ready, id)
        if (phase === 'raid') return { ...ready, sideboard }
        const fixed = ready.gear!.find(k => k !== base)!
        const other = kit.breakers.find(k => k !== base && k !== fixed)!
        return { ...ready, gear: ordered(free ? id : other, fixed), sideboard }
      }
      const a = run(loadout(base), seed, base, base, free)
      const b = run(loadout(alt), seed, base, alt, free)
      assert.deepEqual(a.opening, b.opening)
      console.log([seed, level, ready.runner, ready.corp, ready.job, ready.dossier?.ice, free ? 'free' : 'paid',
        base, alt, a.win, b.win, a.installed, b.installed].join(','))
    }
  }
}
