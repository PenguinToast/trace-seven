// From game/: BASELINE=/path/to/old/game/ai.ts OPPONENTS='medium hard' ./with-bun bun bench/paired.ts 4 holdout
// Optional CORP, RUNNER and SEATS filters take comma- or space-separated keys.
// CARD restricts play to pairings containing that card or identity.
// Each JSON line compares Hard against the same baseline opponent on the same deals.
import { resolve } from 'node:path'
import { choose, type Context, type Difficulty, type Memory } from '../ai.ts'
import { exposedIncome } from '../ai/corp/install.ts'
import { defaultServer } from '../ai/corp/scoring.ts'
import { leechCounters, planBreak } from '../ai/encounters.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { isAgenda, remote } from '../ai/shared.ts'
import { rank } from '../ai/policy.ts'
import { cards } from '../catalog.ts'
import { Match } from '../engine.ts'
import { constructedPairs, library } from '../lists.ts'
import { levels, sides } from '../protocol.ts'
import type { Action, Side } from '../types.ts'

const samples = Number(process.argv[2] ?? 1), prefix = process.argv[3] ?? 'paired'
if (!Number.isSafeInteger(samples) || samples < 1) throw Error('Expected positive samples per pairing')
if (!process.env.BASELINE) throw Error('Set BASELINE to the earlier ai.ts')
const baseline: typeof choose = (await import(resolve(process.env.BASELINE))).choose
if (typeof baseline !== 'function') throw Error('Expected a policy exporting choose')

function select<T extends string>(name: string, choices: readonly T[], fallback = choices) {
  if (!process.env[name]) return fallback
  const keys = new Set(process.env[name].trim().split(/[\s,]+/))
  const selected = choices.filter(k => keys.has(k))
  if (selected.length !== keys.size) throw Error('Unknown ' + name + ' filter: ' + process.env[name])
  return selected
}
const opponents = select<Difficulty>('OPPONENTS', levels, ['hard'])
const seats = select('SEATS', sides)
const decks = (s: Side) => select(s.toUpperCase(), Object.keys(library).filter(k => library[k].side === s))
const corps = decks('corp'), runners = decks('runner')
const card = process.env.CARD
const includesCard = (k: string) => !card || library[k].identity === card || library[k].cards[card] > 0
const pairs = [
  ['starter-corp', 'starter-runner'], ['boosted-corp', 'boosted-runner'], ...constructedPairs(library),
].filter(([c, r]) => corps.includes(c) && runners.includes(r) && (includesCard(c) || includesCard(r)))
if (!pairs.length) throw Error('No compatible deck pairs')

const tally = () => ({ deals: 0, decisions: 0, changedDeals: 0, changedDecisions: 0, firstChanges: 0 })
const counters = () => ({
  all: tally(), agendaHeavyHQ: tally(), uncheckedRemote: tally(),
  charged: tally(), discount: tally(), leechEncounter: tally(),
  exposedAsset: tally(), exposedIncome: tally(),
  recovery: tally(), fundedRecovery: tally(),
})
type Category = keyof ReturnType<typeof counters>

// These groups can overlap. A cheaper break is an opportunity, not proof
// that Leech caused a change or that the rest of the server is passable.
function opportunities(x: Context, played: Action) {
  const { v } = x
  const groups: Category[] = ['all']
  if (v.side === 'corp' && v.actions.filter(a => a.pickPurpose === 'recover').length >= 2) {
    groups.push('recovery')
    if (v.corp.credits >= 10) groups.push('fundedRecovery')
  }
  if (v.side === 'runner' && v.phase === 'encounter-ice' && v.actions.some(a => a.id === 'leech'))
    groups.push('leechEncounter')
  if (v.phase !== 'action' || !v[v.side].clicks || v.active !== v.side) return groups
  if (v.side === 'corp' && v.corp.hand.length && v.corp.hand.filter(isAgenda).length * 2 >= v.corp.hand.length)
    groups.push('agendaHeavyHQ')
  if (v.side === 'runner' && v.servers.some(s => remote(s) && x.m.reached?.[s.id] && x.m.runs?.[s.id] === 1 &&
      s.root.length === 1 && !s.root[0].id && !x.m.checked?.includes(s.root[0].uid))) groups.push('uncheckedRemote')
  if (v.side === 'corp' && played.kind === 'play' && played.server && played.id &&
      cards[played.id]?.type === 'asset' && !x.server(played.server)?.ice.length) {
    groups.push('exposedAsset')
    const card = x.face(played.card)
    if (card && exposedIncome(x, x.server(played.server) ?? defaultServer, card)) groups.push('exposedIncome')
  }
  const charges = leechCounters(x)
  if (charges) {
    groups.push('charged')
    if (v.servers.some(s => s.ice.some(f => f.id && planBreak(x, f, s, '', charges).spent > 0)))
      groups.push('discount')
  }
  return groups
}

function compare(c: string, r: string, seat: Side, opponent: Difficulty) {
  const coverage = counters()
  const changes = []
  let improved = 0, worsened = 0, bothWon = 0, bothLost = 0
  for (let i = 0; i < samples; i++) {
    const seed = [prefix, c, r, i].join('-')
    const seen = new Set<Category>(), changed = new Set<Category>()
    let first: { seed: string; step: number; turn: number; groups: Category[]; before: string; after: string } | undefined
    // Measure the candidate on every baseline menu. Update its separate
    // memory with the action actually played, even after a disagreement.
    const play = (candidate: boolean): Side => {
      const game = new Match(seed, library[c], library[r])
      const memory: Record<Side, Memory> = { corp: {}, runner: {} }, shadow: Memory = {}
      for (let step = 1; !game.winner; step++) {
        if (step > 4000) throw Error(`Stall ${seed} ${seat} vs ${opponent} candidate=${candidate}`)
        const side = game.actingSeat, v = game.project(side)
        const policy = candidate && side === seat ? choose : baseline
        const key = policy(v, side === seat ? 'hard' : opponent, memory[side])
        if (!candidate && side === seat) {
          const x = observeDecision(v, 'hard', shadow)
          const actual = v.actions.find(a => a.key === key)!
          const proposed = rank(x)!.action
          const groups = opportunities(x, actual)
          for (const k of groups) {
            const t = coverage[k]
            seen.add(k)
            t.decisions++
            if (key !== proposed.key) {
              changed.add(k)
              t.changedDecisions++
              if (!first) t.firstChanges++
            }
          }
          if (!first && key !== proposed.key)
            first = { seed, step, turn: v.turn, groups, before: actual.label, after: proposed.label }
          rememberAction(x, actual, shadow)
        }
        game.apply(side, key)
      }
      return game.winner
    }
    const before = play(false) === seat
    // If every action matched, deterministic play follows the same line.
    const after = first ? play(true) === seat : before
    if (first) changes.push({ ...first, beforeWin: before, afterWin: after })
    for (const k of seen) coverage[k].deals++
    for (const k of changed) coverage[k].changedDeals++
    if (before && after) bothWon++
    else if (before) worsened++
    else if (after) improved++
    else bothLost++
  }
  return { c, r, seat, opponent, prefix, samples, bothWon, bothLost, improved, worsened,
    net: improved - worsened, coverage, changes }
}

// Keep detailed JSONL on stdout and a compact per-seat report on stderr.
for (const opponent of opponents) {
  for (const seat of seats) {
    let changed = 0, gained = 0, lost = 0
    for (const [c, r] of pairs) {
      const row = compare(c, r, seat, opponent)
      changed += row.coverage.all.changedDeals
      gained += row.improved
      lost += row.worsened
      console.log(JSON.stringify(row))
    }
    console.error(`${seat} vs ${opponent}: ${changed}/${pairs.length * samples} deals changed, ` +
      `${gained} wins gained, ${lost} lost, net ${gained - lost}`)
  }
}
