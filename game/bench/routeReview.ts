// Replay from the same deal with just the chosen operation unavailable.
// Keep its slot, its other uses (e.g. a discard), and both starting lists.
// Only the evaluator follows physical cards across hidden-zone handle changes.
import { observeDecision, rememberAction, type Memory } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { policyRoll } from '../policyRoll.ts'
import { isAgenda, left, spec, stealValue } from '../ai/shared.ts'
import type { Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import type { Piece } from '../engine/api.ts'
import { library } from '../lists.ts'
import { cardHints } from '../registry.ts'
import type { Action, Side, View } from '../types.ts'
import { recoveryLists, scoringLists } from './scoringLists.ts'

function resources(g: Match) {
  const v = g.project('corp')
  return {
    credits: v.corp.credits, cards: v.corp.hand.length,
    corp: v.corp.points, runner: v.runner.points,
    archives: v.corp.discard.filter(isAgenda).reduce((n, f) => n + stealValue(f.id!, true), 0),
    toWin: v.runner.goal - v.runner.points,
    centralIce: v.servers.filter(s => ['hq', 'rd'].includes(s.id)).reduce((n, s) => n + s.ice.length, 0),
  }
}

type Play = {
  id: string
  step: number
  turn: number
  before: ReturnType<typeof resources>
  hand: Piece[]
  discard: Piece[]
  first: string
  target?: Piece
  scored?: number
  stolen?: number
  after?: ReturnType<typeof resources>
}

// Record the deepest opportunity seen per title per game. Repeated menus
// on the same turn are not independent attempts.
const stages = ['offered', 'free', 'target', 'setup', 'funded', 'outbid', 'played'] as const
function stage(v: View, a: Action, score: number) {
  if (score > 0) return 5
  if (a.secondary || v.servers.some(s => s.root.some(isAgenda))) return 0
  const route = cardHints[a.id!]!.advancedInstall!
  const { hand, discard, clicks, credits } = v.corp
  const pool = a.poolAfter ?? credits - (a.creditCost ?? 0)
  if (route.from === 'archives') {
    if (!discard.some(isAgenda) && !hand.some(f => cardHints[f.id!]?.outsideHQBonus)) return 1
    if (discard.some(t => isAgenda(t) && left(t) <= route.counters)) return 4
    const sites = v.servers.filter(s => s.id.startsWith('remote') && s.ice.length)
    if (!sites.length) return 2
    return sites.some(s => s.ice.some(t => t.rezzed || (spec(t).cost ?? 0) <= pool)) ? 4 : 3
  }
  const ambush = hand.some(f => cardHints[f.id!]?.accessDamage?.perAdvancement)
  const agendas = hand.filter(t => isAgenda(t) && (left(t) > 3 || ambush))
  if (!agendas.length) return 1
  const ice = hand.filter(f => spec(f).type === 'ice')
  if (clicks <= (a.clickCost ?? 1) || !ice.length) return 2
  // A printed-cost screen, before testing the actual ice against the rig.
  const need = Math.max(0, Math.min(...agendas.map(left)) - route.counters)
  const reserve = Math.max(0, need - (3 - need))
  return need <= 3 && ice.some(t => (spec(t).cost ?? 0) + reserve <= pool) ? 4 : 3
}

function simulate(seed: string, corp: Deck, runner: Deck, block?: Play) {
  const g = new Match(seed, corp, runner)
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const plays = new Map<string, Play>()
  const opportunities: Record<string, number> = {}
  let step = 0
  while (!g.winner) {
    if (++step > 4000) throw Error('Stalled on ' + seed)
    let v = g.project(g.active)
    if (v.side !== v.decision) v = g.project(v.decision)
    const menu = v.side === 'corp' && v.phase === 'action' && v.active === 'corp'
    if (menu && block && step >= block.step)
      v = { ...v, actions: v.actions.filter(a => a.kind !== 'play' || a.id !== block.id) }
    const x = observeDecision(v, 'hard', memory[v.side], v.side === 'corp' ? runner.cards : corp.cards)
    const scores = menu && !block ? new Map<string, number>() : undefined
    const { action: a } = rank(x, scores, policyRoll(seed, v, g.decisionNumber, process.env.AI_SALT))!
    rememberAction(x, a, memory[v.side])
    if (menu && !block) for (const t of v.actions) {
      if (t.kind !== 'play' || !t.id || !cardHints[t.id]?.advancedInstall) continue
      const level = a === t ? 6 : stage(v, t, scores!.get(t.key) ?? 0)
      opportunities[t.id] = Math.max(opportunities[t.id] ?? 0, level)
    }
    // First use per operation. Later uses of that print are also disabled
    // in its control, so each end result is counted only once per print.
    const route = menu && a.kind === 'play' && a.id && cardHints[a.id]?.advancedInstall
    const id = block ? step === block.step && block.id : route && a.id
    if (id && !plays.has(id)) {
      const hand = [...g.corp.hand], discard = [...g.corp.discard]
      const play: Play = { id, step, turn: g.turn, before: resources(g), hand, discard, first: a.label }
      if (block) {
        if (!menu || !block.target || block.turn !== g.turn) throw Error('Invalid fork on ' + seed)
        play.target = hand[block.hand.indexOf(block.target)] ?? discard[block.discard.indexOf(block.target)]
        if (play.target?.id !== block.target.id || JSON.stringify(play.before) !== JSON.stringify(block.before)) throw Error('Different target on ' + seed)
      }
      plays.set(id, play)
    }
    g.apply(v.side, a.key)
    for (const play of plays.values()) {
      if (!play.target && g.turn === play.turn && g.active === 'corp')
        play.target = g.servers.flatMap(s => s.root).find(t => t.card.type === 'agenda' &&
          (play.hand.includes(t) || play.discard.includes(t)))
      if (play.target && play.scored == null && play.stolen == null) {
        if (g.corp.scored.includes(play.target)) play.scored = g.turn - play.turn
        if (g.runner.scored.includes(play.target)) play.stolen = g.turn - play.turn
      }
      if (!play.after && (g.winner || (g.turn === play.turn + 1 && g.active === 'runner')))
        play.after = resources(g)
    }
  }
  return { plays, opportunities, winner: g.winner, end: resources(g), source: g.project('corp').agendaWin?.from }
}

function outcome(run: ReturnType<typeof simulate>, id: string) {
  const { first, scored, stolen, after } = run.plays.get(id)!
  return { first, scored, stolen, after, winner: run.winner, end: run.end, source: run.source }
}

const [prefix = 'select-lists', reps = '15'] = process.argv.slice(2)
const shard = Number(process.env.SHARD ?? 0), shards = Number(process.env.SHARDS ?? 1)
if (![+reps, shard, shards].every(Number.isSafeInteger) || +reps < 1 || shard < 0 || shard >= shards)
  throw Error('Expected positive repetitions and a valid zero-based shard')
// Preserve the existing deal names for natural checks. Keep targeted
// matchups separate so they cannot inflate the ordinary recovery rate.
const sample = process.env.RECOVERY
if (sample && sample !== 'natural' && sample !== 'enriched') throw Error('Expected RECOVERY=natural or enriched')
const { corps, runners } = sample === 'enriched' ? recoveryLists() : { corps: scoringLists(), runners: library }
const selected = process.env.CORP?.split(',')
for (const [c, corp] of Object.entries(corps)) {
  if (selected && !selected.includes(c)) continue
  if (!Object.keys(corp.cards).some(id => cardHints[id]?.advancedInstall)) continue
  if (sample && !corp.cards.kakurenbo) continue
  for (const [r, runner] of Object.entries(runners)) {
    if (runner.side !== 'runner' || ['starter', 'boosted'].includes(runner.format)) continue
    for (let i = shard; i < +reps; i += shards) {
      const seed = [prefix, c, r, i].join('/')
      const run = simulate(seed, corp, runner)
      const offers = Object.fromEntries(Object.entries(run.opportunities).map(([id, level]) => [id, stages[level]]))
      const plays = Array.from(run.plays.values(), play => {
        const { id, turn, before, target } = play
        if (!target) throw Error('No agenda installed with ' + id + ' on ' + seed)
        const control = simulate(seed, corp, runner, play)
        const fromHQ = play.hand.includes(target)
        return {
          id, turn, before, target: target.id, from: fromHQ ? 'hand' : 'discard',
          // Remove only the chosen copy, before subsequent draws, sabotage or discards.
          remainingArchives: before.archives - (fromHQ ? 0 : stealValue(target.id, true)),
          used: outcome(run, id), skipped: outcome(control, id),
        }
      })
      console.log(JSON.stringify({ seed, winner: run.winner, offers, plays }))
    }
  }
}
