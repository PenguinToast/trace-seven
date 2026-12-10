// From game/: BASELINE=/path/to/old/game/ai.ts ./with-bun bun bench/endgames.ts split-public/0/2190
// Use TRACE=1 for decisions, or --exhausted / --fresh / --holdout for a batch.
import { resolve } from 'node:path'
import { decide, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { library } from '../lists.ts'
import { policyRoll } from '../policyRoll.ts'
import type { Side } from '../types.ts'
import { worlds2026 } from './worlds2026.ts'

const decks = [...new Map(Object.values({ ...library, ...worlds2026().decks }).map(d =>
  [JSON.stringify([d.identity, Object.entries(d.cards).sort()]), d])).values()]
const runners = decks.filter(d => d.side === 'runner')
const pairs = decks.filter(d => d.side === 'corp').flatMap(c => runners.map(r => [c, r]))
const baseline = process.env.BASELINE
if (!baseline) throw Error('Set BASELINE to the previous game/ai.ts')
const old: typeof decide = (await import(resolve(baseline))).decide
if (typeof old !== 'function') throw Error('Expected a pilot exporting decide')

function compare(seed: string, exhaustedOnly = false) {
  const j = Number(seed.split('/').at(-1))
  if (!pairs[j]) throw Error('Unknown pairing in ' + seed)
  const [c, r] = pairs[j]
  function play(corp: typeof decide, runner: typeof decide) {
    const game = new Match(seed, c, r)
    const memory: Record<Side, Memory> = { corp: {}, runner: {} }
    if (process.env.TRACE) console.error(seed, c.identity, r.identity,
      'Corp', corp === old ? 'baseline' : 'current', 'Runner', runner === old ? 'baseline' : 'current')
    let firstScore = 0, surplusCredits = 0
    for (let k = 0; !game.winner && k <= 4000; k++) {
      const side = game.actingSeat, v = game.project(side)
      const pilot = side === 'corp' ? corp : runner
      const list = side === 'corp' ? r.cards : c.cards
      const { action, reason } = pilot(v, 2, memory[side], list, true, policyRoll(seed, v))
      if (side === 'corp' && action.kind === 'score') firstScore ||= game.turn
      if (side === 'corp' && action.kind === 'credit' && v.corp.credits >= 15 &&
          !v.servers.some(s => s.root.some(f => f.counters?.advancement))) surplusCredits++
      if (process.env.TRACE) console.error(game.turn, side, v.corp.deck, action.label, reason)
      game.apply(side, action.key)
    }
    const end = game.project('corp')
    return { winner: game.winner, condition: game.winCondition ?? 'limit', turn: game.turn,
      firstScore, surplusCredits, points: [end.corp.points, end.runner.points] }
  }
  const prior = play(old, old)
  if (exhaustedOnly && prior.winner && prior.condition !== 'exhaustion') return
  console.log(JSON.stringify({ seed, prior, corp: play(decide, old), runner: play(old, decide), both: play(decide, decide) }))
}

const query = process.argv[2]
if (query === '--exhausted') {
  for (let i = 0; i < 2; i++) for (let j = 0; j < pairs.length; j += 3)
    compare(`split-public/${i}/${j}`, true)
} else if (query === '--fresh' || query === '--holdout') {
  for (const [j, [c, r]] of pairs.entries()) {
    if ((c.format === 'starter') !== (r.format === 'starter')) continue
    if (query === '--fresh') compare(`endgames/0/${j}`)
    else if (j % 3 === 0) compare(`holdout/0/${j}`)
  }
} else if (query && /\/\d+$/.test(query)) compare(query)
else throw Error('Supply a deal seed, --exhausted, --fresh or --holdout')
