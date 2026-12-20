import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { cashGain } from './turnAssets.ts'
import { flatlineBlocked, meatBonus, meatShield, operationHit } from '../historicalDamage.ts'
import { quote } from '../resources.ts'
import { operationEffects } from './operationEffects.ts'
import { replayTags } from './tagSteps.ts'
import { traceBoostNeeded, traceScore } from '../trace.ts'
import { counters, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { defaultServer, scoringBlocked, scoringPoints } from './scoring.ts'

const discount = (f: Face) => f.suppressed ? 0 : cardHints[f.id!]?.localScoreDiscount ?? 0
const freshAdvance = (f: Face) => {
  const action = cardHints[f.id!]?.agendaAction
  return action?.olderTarget ? 0 : action?.advance ?? 0
}
const payByTag = (f: Face) => cardHints[f.id!]?.placeCounters?.amount === 'payUpToTags'
const bank = 'Bank the credits and keep the agenda in HQ for a score next turn.'
const tag = 'A tag can enable a follow-up attack on the Runner or their rig.'

type Menu = Map<Action, Plan>
const menus = new WeakMap<Context, Menu>()

// Stage long-term tools and keep conditional resources for the next
// turn. The shared scorer handles immediate combinations and payments.
function prepare(x: Context) {
  const { v } = x, { corp: c, runner: r, actions } = v
  const results: Menu = new Map()
  function offer(a: Action | undefined, score: number, reason: string) {
    if (a && score > (results.get(a)?.score ?? -Infinity)) results.set(a, plan(score, reason))
  }
  const find = (kind: string, f: Face, s?: Server) =>
    actions.find(a => a.kind === kind && a.card === f.uid && (!s || a.server === s.id))
  const play = (id: string) => actions.find(a => a.kind === 'play' && a.id === id && !a.server && !a.secondary)
  const tags = r.tags ?? 0
  const drain = r.credits >= 4 && c.hand.find(f => cardHints[f.id!]?.drainTaggedCredits)
  const stored = actions.filter(a => a.kind === 'ability' && cardHints[a.id!]?.giveTags?.power && !a.secondary)
  const power = stored.reduce((n, a) => n + counters(x.face(a.card), 'power') * cardHints[a.id!]!.giveTags!.base, 0)
  for (const ready of actions) {
    if (ready.kind !== 'score' || !ready.id) continue
    const hint = cardHints[ready.id]
    if (!hint?.scoreBankThreshold && !hint?.taggedScoreBonus && !hint?.scoreExcess) continue
    const agenda = x.face(ready.card)
    if (!agenda || c.points + scoringPoints(x, agenda) >= c.goal) continue
    if (hint.scoreExcess) {
      const { above, batch, effect } = hint.scoreExcess
      const made = Math.max(0, Math.floor((counters(agenda) - above) / batch))
      const extra = above + (made + 1) * batch - counters(agenda)
      const useful = effect === 'trashRig' ? v.rig.length > made :
        !made && v.servers.flatMap(s => s.ice).filter(t => !t.rezzed && spec(t).cost).length > extra
      if (useful && c.clicks >= extra && c.credits >= extra)
        offer(find('advance', agenda), 41, 'Advance a card that can use the counters.')
    }
    if (hint.taggedScoreBonus && !tags) {
      if (power) offer(stored[0], 43, tag)
      const wins = c.points + scoringPoints(x, agenda) + hint.taggedScoreBonus >= c.goal
      for (const a of actions) {
        const base = cardHints[a.id!]?.abilityTraceTag
        if (a.kind !== 'ability' || base === undefined) continue
        const price = traceBoostNeeded(v, base) + (a.creditCost ?? 0)
        if (price <= c.credits && (wins || price <= 3 * hint.taggedScoreBonus)) offer(a, 42, tag)
      }
    }
    if (!hint.scoreBankThreshold || !c.clicks || c.credits >= hint.scoreBankThreshold) continue
    for (const a of actions) {
      const gain = cashGain(x, a)
      if (gain && c.credits + gain + c.clicks - 1 >= hint.scoreBankThreshold)
        offer(a, 42 + Math.min(6, gain) / 10, 'Use this card to get more out of each click.')
    }
  }
  if (drain && c.clicks && c.credits >= (spec(drain).cost ?? 0) && !tags && power) offer(stored[0], 17, tag)
  if (drain && tags) offer(play(drain.id!), 18, 'Drain the tagged Runner’s credits.')
  const replay = c.hand.find(f => cardHints[f.id!]?.forfeitReplayScore)
  const pair = replay && replayTags(c.scored, cardHints[replay.id!]?.forfeitReplayScore)
  const saved = power + (pair?.effect?.base ?? 0)
  // Bank only against tags we can produce on demand. The Runner can
  // clear current tags during their turn. Never forfeit in anticipation.
  const fundKill = saved > 0 && !flatlineBlocked(v) && c.hand.some(f => {
    const hit = operationHit(f.id!, saved)
    if (!hit || cardHints[f.id!]?.tagDamage?.type !== 'meat') return false
    const attack = quote(x, f)
    const repeat = hit > operationHit(f.id!, power) && replay ? quote(x, replay) : undefined
    const lost = repeat ? pair?.lost ?? 0 : 0
    return attack.clicks + (repeat?.clicks ?? 0) <= 3 && c.credits < attack.cost + (repeat?.cost ?? 0) &&
      hit + meatBonus(v) - lost > r.hand.length + meatShield(v)
  })
  if (c.hand.some(payByTag)) for (const f of c.hand) {
    const base = cardHints[f.id!]?.traceMarginTags
    if (base === undefined) continue
    const { action, cost, clicks } = quote(x, f)
    const score = action && traceScore(x, cost, base, clicks)
    if (score) offer(action, c.points + score.points >= c.goal ? 46 : 29 + score.points, tag)
  }

  const inHQ = c.hand.find(discount)
  const grid = x.roots.find(discount)
  if (!fundKill && !grid && !inHQ) return results
  let income = actions.find(a => a.kind === 'credit'), lift = 1
  for (const a of actions) {
    const gain = cashGain(x, a)
    if (gain > lift) { income = a; lift = gain }
  }
  if (fundKill) offer(income, 24, 'Prepare enough damage to flatline the Runner on a tagged turn.')
  const upgrade = grid ?? inHQ
  if (!upgrade || !c.deck || x.roots.some(isAgenda)) return results
  const stock = c.scored.reduce((n, f) => n + (f.suppressed ? 0 :
    counters(f, 'agenda') * freshAdvance(f)), 0)
  const price = upgrade.rezzed ? 0 : find('rez', upgrade)?.creditCost ?? spec(upgrade).cost ?? 0
  const capacity = 2 + discount(upgrade)
  for (const agenda of c.hand.filter(isAgenda)) {
    if (scoringBlocked(x, agenda, true) || left(agenda) - stock > capacity || left(agenda) - stock <= 2) continue
    const wins = c.points + scoringPoints(x, agenda) >= c.goal
    // A score that yields a saved placement extends the same upgrade
    // to larger agendas. Fund both turns when the next prize is known.
    const saved = freshAdvance(agenda)
    const chain = saved && c.deck >= 2 && c.hand.some(t =>
      isAgenda(t) && left(t) > capacity && left(t) <= capacity + saved)
    if (c.credits < price + 2 + (chain ? 2 : 0)) {
      offer(income, chain ? 12.5 : 8.6, bank)
      continue
    }
    if (grid) continue
    for (const s of [defaultServer, ...v.servers.filter(remote)]) {
      if (s.root.some(t => spec(t).type !== 'upgrade' || spec(t).subtypes.includes('region'))) continue
      offer(find('play', upgrade, s), (chain || wins ? 14 : 11) + Math.min(3, s.ice.length) * 0.2,
        'Keep a way to score without leaving the agenda vulnerable.')
    }
  }
  return results
}

export function tagPlanning(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  const choice = operationEffects(x, a, f)
  if (choice) return choice
  if (x.easy || v.run || v.active !== 'corp') return
  const effect = cardHints[f?.id ?? '']
  if (f && cardHints[v.focus?.id ?? '']?.forfeitReplayScore && c.scored.includes(f)) {
    const pair = replayTags(c.scored, cardHints[v.focus!.id!]?.forfeitReplayScore)
    const wanted = a.pickPurpose === 'forfeit' ? pair.payment.find(t => !v.pickProgress?.picked.includes(t.uid)) : pair.target
    if (wanted) return plan(f === wanted ? 14 : 0, tag)
  }
  // The attack search can override this once it proves a funded finish.
  if (a.kind === 'play' && effect?.forfeitReplayScore) return skip
  if (a.discardCount && (effect?.tagDamage || effect?.forfeitReplayScore) &&
      c.hand.some(t => cardHints[t.id!]?.tagDamage) &&
      c.hand.some(t => cardHints[t.id!]?.forfeitReplayScore && replayTags(c.scored, cardHints[t.id!]?.forfeitReplayScore).effect) &&
      c.hand.filter(t => t.id === f?.id).length === 1)
    return plan(5, 'Prepare enough damage to flatline the Runner on a tagged turn.')
  if (a.discardCount && f && !x.roots.some(isAgenda) && c.hand.some(isAgenda) &&
      (payByTag(f) && (v.runner.tags ?? 0) >= 2 || discount(f) && !x.roots.some(discount)) &&
      c.hand.filter(t => t.id === f.id).length === 1)
    return plan(5, 'Keep the tool that makes the next score possible.')
  if (v.phase !== 'action') return
  let menu = menus.get(x)
  if (!menu) {
    menu = prepare(x)
    menus.set(x, menu)
  }
  const line = menu.get(a)
  if (line) return line
  if (a.kind === 'ability' && effect?.abilityTraceTag !== undefined) return skip
  if (a.kind === 'play') {
    // Preserve a costly scoring tool when a bare remote would only
    // give the Runner a trash. A known follow-up above takes priority.
    if (f && discount(f) && !x.server(a.server)?.ice.length && !x.m.corpStyle?.swarm &&
        !c.hand.some(t => isAgenda(t) && left(t) <= 3)) return skip
  }
}
