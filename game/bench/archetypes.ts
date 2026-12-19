// From game/: ./with-bun bun bench/archetypes.ts 8 style-holdout > /tmp/styles.jsonl
// Play each deal three times. Either disable one seat's deck-style flags or
// leave both intact. The legal menus, own deck counts, identities and all
// card-specific tactics are available to each pilot in every comparison.
// Set CONTROL=scouting to remove the new opponent estimates instead of deck styles.
// To compare the current Runner against an older one with the same older Corp:
// BASELINE=/path/to/game/ai.ts SEAT=runner RUNNER='dive chain' ./with-bun bun bench/archetypes.ts 30 central-fresh
import { resolve } from 'node:path'
import type { choose, Memory } from '../ai.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { corpStrategy } from '../ai/corp/strategy.ts'
import { rank } from '../ai/policy.ts'
import { policyRoll } from '../policyRoll.ts'
import { decks, group, probes } from './probes.ts'
import { Match } from '../engine.ts'
import type { Side } from '../types.ts'

const samples = Number(process.argv[2] ?? 1), prefix = process.argv[3] ?? 'style-holdout'
if (!Number.isSafeInteger(samples) || samples < 1) throw Error('Expected positive samples per pairing')

const baseline: typeof choose | undefined = process.env.BASELINE
  ? (await import(resolve(process.env.BASELINE))).choose : undefined
const seat = process.env.SEAT
const scouting = process.env.CONTROL === 'scouting'
if (process.env.CONTROL && (!scouting || baseline)) throw Error('Use CONTROL=scouting without BASELINE')
if (process.env.BASELINE && typeof baseline !== 'function') throw Error('Expected a policy exporting choose')
if ((baseline || seat) && (!baseline || (seat !== 'corp' && seat !== 'runner')))
  throw Error('Supply both BASELINE and SEAT=corp or SEAT=runner')
const sides: Side[] = seat === 'corp' || seat === 'runner' ? [seat] : ['corp', 'runner']
const tally = () => ({
  wins: 0, gained: 0, lost: 0, changed: 0, inHand: 0, offered: 0, played: 0, controlPlayed: 0,
  archivesRuns: 0, controlArchivesRuns: 0, stoleAside: 0, controlStoleAside: 0,
})
function compare(corp: string, runner: string) {
  const counts = { corp: tally(), runner: tally() }
  const flags: Record<Side, string[]> = { corp: [], runner: [] }
  const signatures = { corp: probes[corp], runner: probes[runner] }
  for (let n = 0; n < samples; n++) {
    const seed = [prefix, corp, runner, n].join('-')
    const keys: string[] = []
    function play(control?: Side) {
      const g = new Match(seed, decks[corp], decks[runner])
      const memory: Record<Side, Memory> = { corp: {}, runner: {} }
      const hand = new Set<Side>(), offered = new Set<Side>(), played = new Set<Side>()
      let changed = false, archivesRuns = 0, stoleAside = false
      for (let step = 0; !g.winner; step++) {
        if (step >= 4000) throw Error('Stall ' + seed + ' ' + control)
        const side = g.actingSeat, v = g.project(side), m = memory[side]
        const list = decks[side === 'corp' ? runner : corp].cards
        const roll = policyRoll(seed, v, g.decisionNumber, process.env.AI_SALT)
        const select = () => {
          if (baseline && (control || side !== seat)) {
            const key = baseline(v, 'hard', m, list, true, roll)
            return v.actions.find(a => a.key === key)!
          }
          const x = observeDecision(v, 'hard', m, list)
          if (side === control) {
            if (scouting) {
              x.opponent = undefined
              x.strategy = corpStrategy(v, 2)
            } else if (side === 'corp') {
              m.corpStyle = { ice: m.corpStyle!.ice, fortress: false, attrition: false, swarm: false,
                horizontal: false, fast: false, punish: false, lethal: false }
            } else {
              x.runnerStyle = () => ({ tags: false, trash: false, stealth: false, sabotage: false,
                events: false, deepDive: false, rd: false })
            }
          } else if (!control && !n && !flags[side].length) {
            const style = side === 'corp' ? m.corpStyle! : x.runnerStyle()
            flags[side] = Object.entries(style).filter(([, value]) => value === true).map(([k]) => k)
          }
          const a = rank(x, undefined, roll)!.action
          rememberAction(x, a, m)
          return a
        }
        const a = select()
        if (!control) keys.push(a.key)
        else if (keys[step] !== a.key) changed = true
        if (v.active === side && v.phase === 'action' && v[side].clicks) {
          const match = (id?: string) => !!id && signatures[side].includes(id)
          if (v[side].hand.some(f => match(f.id))) hand.add(side)
          if (v.actions.some(o => o.kind === 'play' && match(o.id))) offered.add(side)
          if (a.kind === 'play' && match(a.id)) played.add(side)
        }
        if (a.kind === 'run' && a.server === 'archives') archivesRuns++
        if (a.access === 'steal' && !v.run && v.focus?.otherZone === 'aside') stoleAside = true
        g.apply(side, a.key)
      }
      return { winner: g.winner, changed, hand, offered, played, archivesRuns, stoleAside }
    }
    const normal = play()
    for (const side of sides) {
      const control = play(side), t = counts[side]
      const won = normal.winner === side
      t.wins += Number(won)
      t.gained += Number(won && control.winner !== side)
      t.lost += Number(!won && control.winner === side)
      t.changed += Number(control.changed)
      t.inHand += Number(normal.hand.has(side))
      t.offered += Number(normal.offered.has(side))
      t.played += Number(normal.played.has(side))
      t.controlPlayed += Number(control.played.has(side))
      if (side === 'runner') {
        t.archivesRuns += normal.archivesRuns
        t.controlArchivesRuns += control.archivesRuns
        t.stoleAside += Number(normal.stoleAside)
        t.controlStoleAside += Number(control.stoleAside)
      }
    }
  }
  return { corp, runner, prefix, samples, flags, signatures, control: baseline ? 'baseline' : scouting ? 'scouting off' : 'style flags off',
    counts: Object.fromEntries(sides.map(side => [side, counts[side]])) }
}
for (const c of group('corp')) for (const r of group('runner'))
  console.log(JSON.stringify(compare(c, r)))
