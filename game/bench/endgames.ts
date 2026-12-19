// From game/: BASELINE=/path/to/old/game/ai.ts ./with-bun bun bench/endgames.ts split-public/0/2190
// Use TRACE=1 for decisions, or --exhausted / --fresh / --holdout / --contests for a batch.
// --first-advance [contests/1/275] uses BASELINE at ca9d2228 and OLDER at 0038a2c6.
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
    let lastSteal: string | undefined
    let inspected = -1
    const threeAdvance = { installed: 0, concealed: 0 }
    // Track the actual copy. Installation changes its public handle.
    let scored = -1, stolen = -1
    const afterScore = { installs: 0, scores: 0 }, afterSteal = { installs: 0, scores: 0 }
    let follow: { card: { uid: string }; by: number; count: typeof afterScore } | undefined
    for (let k = 0; !game.winner && k <= 4000; k++) {
      const side = game.actingSeat, v = game.project(side)
      const pilot = side === 'corp' ? corp : runner
      const list = side === 'corp' ? r.cards : c.cards
      const { action, reason } = pilot(v, 2, memory[side], list, true, policyRoll(seed, v, game.decisionNumber))
      if (game.active === 'runner' && game.turn !== inspected) {
        inspected = game.turn
        for (const s of game.servers) for (const t of s.root) {
          if (t.installed !== game.serial - 1 || t.card.type !== 'agenda' || t.card.advancement !== 3) continue
          threeAdvance.installed++
          if (!t.counters.advancement) threeAdvance.concealed++
        }
      }
      if (side === 'corp' && action.kind === 'score') {
        firstScore ||= game.turn
        if (follow && action.card === follow.card.uid && game.turn <= follow.by) follow.count.scores++
        const f = v.servers.flatMap(s => s.root).find(t => t.uid === action.card)
        if (f && !f.installedThisTurn) scored = game.turn
      }
      if (action.access === 'steal') {
        // A central can be breached from another server or outside a run.
        const from = v.accessing?.from
        lastSteal = from?.startsWith('remote') ? 'remote' : from
        if (lastSteal === 'remote') stolen = game.turn
      }
      if (side === 'corp' && action.kind === 'play' && action.server) {
        const count = scored === game.turn ? afterScore : stolen === game.turn - 1 ? afterSteal : undefined
        const card = count && game.corp.hand.find(t => t.uid === action.card && t.card.type === 'agenda')
        if (count && card) {
          count.installs++
          follow = { card, by: game.turn + 1, count }
        }
      }
      if (side === 'corp' && action.kind === 'credit' && v.corp.credits >= 15 &&
          !v.servers.some(s => s.root.some(f => f.counters?.advancement))) surplusCredits++
      if (process.env.TRACE) console.error(game.turn, side, v.corp.deck, action.label, reason)
      game.apply(side, action.key)
    }
    const end = game.project('corp')
    return { winner: game.winner, condition: game.winCondition ?? 'limit', turn: game.turn,
      firstScore, surplusCredits, lastSteal, points: [end.corp.points, end.runner.points], afterScore, afterSteal, threeAdvance }
  }
  const prior = play(old, old)
  if (exhaustedOnly && prior.winner && prior.condition !== 'exhaustion') return
  console.log(JSON.stringify({ seed, prior, corp: play(decide, old), runner: play(old, decide), both: play(decide, decide) }))
}

const query = process.argv[2]
if (query === '--first-advance') {
  const { firstAdvance } = await import('./firstAdvance.ts')
  if (!process.env.OLDER) throw Error('Set OLDER to the earlier game/ai.ts')
  const older: typeof decide = (await import(resolve(process.env.OLDER))).decide
  if (typeof older !== 'function') throw Error('Expected a pilot exporting decide')
  const seed = process.argv[3]
  const index = Number(seed?.split('/').at(-1))
  if (seed && (!/\/\d+$/.test(seed) || !pairs[index])) throw Error('Unknown deal seed')
  for (const [j, [c, r]] of pairs.entries()) {
    if (seed ? j !== index : (c.format === 'starter') !== (r.format === 'starter')) continue
    const row = firstAdvance(seed ?? `contests/1/${j}`, c, r, old, older)
    if (row) console.log(JSON.stringify(row))
    else if (seed) console.error('First difference was not a discretionary advance.')
  }
} else if (query === '--exhausted') {
  for (let i = 0; i < 2; i++) for (let j = 0; j < pairs.length; j += 3)
    compare(`split-public/${i}/${j}`, true)
} else if (query === '--fresh' || query === '--holdout' || query === '--contests') {
  for (const [j, [c, r]] of pairs.entries()) {
    if ((c.format === 'starter') !== (r.format === 'starter')) continue
    if (query === '--contests') compare(`contests/${process.argv[3] ?? 1}/${j}`)
    else if (query === '--fresh') compare(`endgames/0/${j}`)
    else if (j % 3 === 0) compare(`holdout/0/${j}`)
  }
} else if (query && /\/\d+$/.test(query)) compare(query)
else throw Error('Supply a deal seed, --exhausted, --fresh, --holdout, --contests or --first-advance')
