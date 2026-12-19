// Isolate scouting on one seat with an identical opponent and deal.
// ./with-bun bun bench/scouting.ts 10 read-holdout > /tmp/reads.jsonl
// CONTROL=closed keeps public scouting and removes only the starting list.
// STOCK=1 OPPONENT_POLICY=/path/to/game/ai.ts ./with-bun bun bench/scouting.ts 3 hidden-reads
import { resolve } from 'node:path'
import { choose, type Context, type Memory } from '../ai.ts'
import { context } from '../ai/context.ts'
import { corpStrategy } from '../ai/corp/strategy.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { policyRoll } from '../policyRoll.ts'
import { Match } from '../engine.ts'
import { constructedPairs, library } from '../lists.ts'
import { cardHints } from '../registry.ts'
import { cards } from '../catalog.ts'
import type { Side } from '../types.ts'
import { decks, group } from './probes.ts'

const samples = Number(process.argv[2] ?? 1), prefix = process.argv[3] ?? 'read-holdout'
if (!Number.isSafeInteger(samples) || samples < 1) throw Error('Expected positive samples per pairing')
const closed = process.env.CONTROL === 'closed'
if (process.env.CONTROL && !closed && process.env.CONTROL !== 'scouting')
  throw Error('Expected CONTROL=closed or scouting')
const fixed: typeof choose = process.env.OPPONENT_POLICY
  ? (await import(resolve(process.env.OPPONENT_POLICY))).choose : choose
if (typeof fixed !== 'function') throw Error('Expected an opponent policy exporting choose')
const pairs = process.env.STOCK === '1'
  ? [['starter-corp', 'starter-runner'], ['boosted-corp', 'boosted-runner'], ...constructedPairs(library)]
  : group('corp').flatMap(c => group('runner').map(r => [c, r]))
const seats: Side[] = ['corp', 'runner']
if (process.env.SEAT && !seats.some(s => s === process.env.SEAT)) throw Error('Expected SEAT=corp or runner')

function compare(c: string, r: string, seat: Side, seed: string) {
  const other = seat === 'corp' ? 'runner' : 'corp'
  const opponentDeck = decks[other === 'runner' ? r : c]
  const ownDeck = decks[seat === 'corp' ? c : r]
  function disagreement(game: Match, x: Context, step: number, before: string, after: string, reason: string) {
    const v = x.v
    const { seen, possible, tagPlan, remaining } = x.opponent!
    // Hidden locations are for the audit only. Both actions are already fixed.
    const ids = seat === 'runner'
      ? ['measured_response', 'anemone', ...Object.keys(cardHints).filter(id => {
          const hint = cardHints[id]
          return hint?.tagDamage || hint?.accessDamage || hint?.stealDamage
        })]
      : Object.keys(opponentDeck.cards).filter(id => cards[id].type === 'event' && cardHints[id]?.access)
    const threats = ids.map(id => ({
      id, seen: seen[id] ?? 0, possible: possible(id), copies: opponentDeck.cards[id] ?? 0,
      hand: game[other].hand.filter(f => f.card.id === id).length,
      deck: game[other].deck.filter(f => f.card.id === id).length,
    }))
    return { step, turn: v.turn, before, after,
      reason, remaining, tagPlan, threats, tags: v.runner.tags, grip: v.runner.hand.length,
      clicks: v[seat].clicks, corpCredits: v.corp.credits, runnerCredits: v.runner.credits }
  }
  function play(mode: 'on' | 'off' | 'skipFirst' | 'onlyFirst') {
    const game = new Match(seed, decks[c], decks[r])
    const memory: Memory = {}, rival: Memory = {}
    let first: ReturnType<typeof disagreement> | undefined
    for (let step = 1; !game.winner; step++) {
      if (step > 4000) throw Error('Stall ' + seed)
      const side = game.actingSeat, v = game.project(side)
      if (side === other) {
        game.apply(side, fixed(v, 'hard', rival, ownDeck.cards, true, policyRoll(seed, v, game.decisionNumber, process.env.AI_SALT)))
        continue
      }
      const x = observeDecision(v, 'hard', memory, opponentDeck.cards)
      // Until the first disagreement both policies have the same history.
      // Keep observation active in both and toggle only its use for ranking.
      const on = first ? mode === 'on' || mode === 'skipFirst' : mode === 'on' || mode === 'onlyFirst'
      const off = () => closed ? context(v, 'hard', memory)
        : { ...x, opponent: undefined, strategy: corpStrategy(x.v, 2) }
      const active = on ? x : off()
      const roll = policyRoll(seed, v, game.decisionNumber, process.env.AI_SALT)
      const pick = rank(active, undefined, roll)!
      if (!first && x.opponent) {
        const alternative = rank(on ? off() : x, undefined, roll)!
        if (pick.action.key !== alternative.action.key) {
          const before = on ? alternative : pick
          const after = on ? pick : alternative
          first = disagreement(game, x, step, before.action.label, after.action.label, after.reason)
        }
      }
      rememberAction(active, pick.action, memory)
      game.apply(seat, pick.action.key)
    }
    return { won: game.winner === seat, first }
  }
  const { won, first } = play('on')
  if (!first) return { won }
  const control = play('off')
  if (first.step !== control.first?.step || first.before !== control.first.before || first.after !== control.first.after)
    throw Error('Different first disagreement on ' + seed)
  const swaps = won === control.won ? undefined : { skipFirst: play('skipFirst').won, onlyFirst: play('onlyFirst').won }
  return { won, change: { seed, beforeWin: control.won, afterWin: won, ...first, ...swaps } }
}

for (const seat of seats) {
  if (process.env.SEAT && seat !== process.env.SEAT) continue
  for (const [c, r] of pairs) {
    const changes = []
    const wonDeals = []
    for (let n = 0; n < samples; n++) {
      const result = compare(c, r, seat, [prefix, c, r, n].join('-'))
      if (result.won) wonDeals.push(n)
      if (result.change) changes.push(result.change)
    }
    console.log(JSON.stringify({ c, r, seat, prefix, samples, control: closed ? 'closed' : 'scouting off',
      wins: wonDeals.length, wonDeals, changes }))
  }
}
