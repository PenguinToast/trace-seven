import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, has, isAgenda, left, plan, remote, skip, spec, stealValue } from '../shared.ts'
import { corpTraits } from '../traits.ts'
import { scoringDefense, serverDefense } from './defense.ts'
import { contestBank } from '../runEconomy.ts'
import { centralAccesses } from './agendaRisk.ts'
import { drawCount } from './drawCount.ts'
import { nextScore } from './recycling.ts'
import { defaultServer, findScoringLine, lethalScore, scoringPoints } from './scoring.ts'
import { lethalTagDamage } from './tactics.ts'

const printed = (id: string, i: number): Face => ({ id, uid: 'look-' + i })

// Removing a cover card can promote the winner even when the Runner
// has optional multiaccess. Check one ordinary access as well.
export function exposesTop(x: Context, position: number, count = 1) {
  const top = x.rd, rd = x.server('rd')
  if (!rd || !top || position + count > top.length) return false
  const need = x.v.runner.goal - x.v.runner.points
  const points = (ids: string[]) => ids.reduce((n, id) => n + (cards[id]?.type === 'agenda' ? stealValue(id) : 0), 0)
  const next = top.slice()
  next.splice(position - 1, count)
  if (![1, centralAccesses(x.v, rd)].some(n =>
    points(top.slice(0, n)) < need && points(next.slice(0, n)) >= need)) return false
  const guard = scoringDefense(x, rd, x.v.corp.credits)
  return !guard.stop && guard.tax <= contestBank(x.v, 3)
}

// The known cards must finish the game with the clicks left *after*
// the draws. Never budget an unknown operation or a second use of a tool.
export function winningDraw(x: Context, count: number, clicks: number) {
  const ids = x.rd?.slice(0, count)
  if (!ids?.some(Boolean) || clicks < 1) return false
  const corp = { ...x.v.corp, clicks, hand: x.v.corp.hand.concat(ids.filter(Boolean).map(printed)) }
  return winningHand({ ...x, v: { ...x.v, phase: 'action', corp } }) && !winningHand(x)
}

function winningHand(x: Context) {
  const { corp: c, runner: r } = x.v
  if (r.tags && c.hand.some(f => cardHints[f.id!]?.tagDamage &&
      (lethalTagDamage(x, f, 'now') || lethalTagDamage(x, f, 'fund')))) return true
  const installed = x.roots.find(isAgenda)
  for (const f of installed ? [installed] : c.hand.filter(isAgenda)) {
    const sites = installed ? x.v.servers.filter(s => s.root.includes(f))
      : [defaultServer, ...x.v.servers.filter(s => remote(s) && s.root.every(t => spec(t).type === 'upgrade'))]
    for (const s of sites) {
      const line = findScoringLine(x, s, f, !installed)
      if (line && (c.points + scoringPoints(x, f) >= c.goal ||
          lethalScore(x, f, c.credits - line.cost - Math.max(0, left(f) - line.amount)))) return true
    }
  }
  return false
}

// Compare complete keeps. Two cards together can fund a score or a
// flatline even if neither card would be the best single draw.
function finish(x: Context, hand: Face[], discard = x.v.corp.discard) {
  const corp = { ...x.v.corp, hand, discard }
  if (x.v.runner.tags && hand.some(f => cardHints[f.id!]?.tagDamage &&
      lethalTagDamage({ ...x, v: { ...x.v, corp } }, f, 'now'))) return 100
  const points = nextScore(x, hand, discard)
  return corp.points + points >= corp.goal ? 100 : points * 10
}

function pressure(x: Context) {
  const s = x.strategy
  return Number(s.multiHQ) + s.repeatHQ - Number(s.multiRD) - s.repeatRD
}

function value(x: Context, f: Face, hand: Face[]) {
  const c = x.v.corp, id = f.id!, hint = cardHints[id]
  const held = has(hand, id)
  if (spec(f).unique && (has(x.roots, id) || held)) return 0
  if (isAgenda(f)) {
    if (hand.some(isAgenda) || x.roots.some(isAgenda)) return -left(f) - pressure(x)
    return 14 - left(f)
  }
  if (hint?.tagDamage && x.v.runner.tags) return 12
  if (hint?.bonusOutsideHQ && cardHints[c.identity.id!]?.installFromTop) return 14
  // Preserve an engine that can finish either player's first agenda.
  // A scoring tool with no target or fuel can wait for another copy.
  if (hint?.firstAgendaDamage && x.m.corpStyle?.lethal && !held && !has(x.roots, id)) {
    const r = x.v.runner
    const hit = hint.firstAgendaDamage.base + hint.firstAgendaDamage.maxPower
    let refill = 0
    for (const key in x.opponent?.list)
      refill += (cardHints[key]?.drawOnGripTrash ?? 0) * x.opponent!.possible(key) / Math.max(1, r.deck + r.hand.length)
    return hit * (1 - refill) > 1 ? 12 : 7
  }
  if (hint?.recycleAdvance) {
    const inPlay = x.roots.some(isAgenda)
    const targets = hand.filter(isAgenda).length
    const fuel = targets - Number(!inPlay) + c.discard.filter(t => t.facedown && isAgenda(t)).length
    return (inPlay || targets) && fuel > 0 && !held ? 10 : 3
  }
  if (hint?.recycleArchives) return hand.some(isAgenda) ? 10 : 5
  if (corpTraits.income.has(id) || spec(f).subtypes.includes('transaction'))
    return c.credits < 5 && (spec(f).cost ?? 0) <= c.credits ? 13 : 6
  if (hint?.advancedInstall || corpTraits.fastAdvance.has(id)) return held ? 4 : 8
  if (spec(f).type === 'ice')
    return !hand.some(t => spec(t).type === 'ice') && (spec(f).cost ?? 0) <= c.credits &&
      x.v.servers.some(s => (s.id === 'hq' || s.id === 'rd') && !s.ice.length) ? 9 : 4
  return held ? 1 : 2
}

function safeArchives(x: Context) {
  const c = x.v.corp, site = x.server('archives')
  const committed = c.discard.filter(isAgenda)
  return x.roots.some(t => {
    if (!t.rezzed || t.suppressed) return false
    const hint = cardHints[t.id!]
    return (hint?.recycleArchives?.count ?? 0) > committed.length ||
      (hint?.recycleAdvance ?? 0) > committed.filter(f => f.facedown).length
  }) || (site && serverDefense(x, site, c.credits).stop)
}

function filter(x: Context, a: Action, f: Face) {
  const c = x.v.corp
  const kept = x.v.actions.filter(t => t.deckPosition && t.key !== a.key && t.id)
    .map(t => ({ id: t.id!, uid: t.card ?? t.key }))
  const hand = c.hand.concat(kept)
  const unsafe = isAgenda(f) && !safeArchives(x)
  const risk = unsafe ? 60 + stealValue(f.id!, true) : 0
  const score = finish(x, hand, c.discard.concat({ ...f, facedown: true }))
  return plan(score - risk - value(x, f, hand), 'Keep a scoring or damage line without exposing agendas in Archives.')
}

function scoreFromTop(x: Context, f: Face) {
  const id = x.v.corp.identity
  if (!isAgenda(f) || !cardHints[id.id!]?.installFromTop || !counters(id, 'power') || x.roots.some(isAgenda)) return false
  // The identity still needs its install click. A power counter alone
  // doesn't pay for the upgrade or the remaining basic advancements.
  const next: Context = { ...x, v: { ...x.v, phase: 'action' } }
  return [defaultServer, ...x.v.servers.filter(s => remote(s) && s.root.every(t => spec(t).type === 'upgrade'))]
    .some(s => findScoringLine(next, s, f, true))
}

function exposed(x: Context, id: string) {
  const s = x.server(id)
  return s && !serverDefense(x, s, x.v.corp.credits).stop
}

function order(x: Context, f: Face) {
  const { v } = x, c = v.corp
  const prior = (v.pickProgress?.orderedPrints ?? []).map(printed)
  const hand = c.hand.concat(prior)
  const start = cardHints[v.focus?.id ?? '']?.optionalStartDraw === 'afterOrder'
  const rating = value(x, f, hand)
  // On a run the Runner may see these cards before we get another click.
  if (!start || v.active === 'runner')
    return plan(isAgenda(f) ? -20 - stealValue(f.id!) : rating, 'Keep agendas below the next R&D accesses.')
  if (scoreFromTop(x, f))
    return plan(-20 - (spec(f).points ?? 0) - Number(!!cardHints[f.id!]?.drawForAgenda),
      'Leave a scoring target in R&D for an install after the draws.')
  // One mandatory draw can hide a single agenda behind a blank. If
  // even that blank won't cover the breach, move the agenda into HQ.
  const pull = isAgenda(f) && !prior.length && exposed(x, 'rd') &&
    (v.actions.filter(t => t.deckPosition && t.id && cards[t.id].type === 'agenda').length > 1 ||
     x.strategy.multiRD || pressure(x) < 0 || !exposed(x, 'hq'))
  return plan((pull ? 19 - left(f) : rating) + finish(x, hand.concat(f)),
    'Draw the missing card for this turn and protect the next R&D access.')
}

function draw(x: Context, count: number, start: boolean) {
  const { v } = x, c = v.corp
  if (c.deck <= count + Number(start)) return skip
  const room = c.handSize - c.hand.length - Number(start)
  if (x.rd?.length) {
    if (v.active === 'corp' && winningDraw(x, count + Number(start), c.clicks) &&
        !(start && winningDraw(x, 1, c.clicks)))
      return plan(32, 'Take the extra draw to win this turn.')
    // At turn start compare what the Runner can access *after*
    // the mandatory draw in both branches.
    if (exposesTop(start ? { ...x, rd: x.rd.slice(1) } : x, 1, count)) return skip
  }
  const known = x.m.orderedDraw
  if (known && known.source === v.focus?.uid) {
    const [first, second, third] = known.cards.map(printed)
    const hand = c.hand.concat(first)
    if (finish(x, hand.concat(second)) > finish(x, hand))
      return plan(12, 'Take both draws to complete a scoring or damage line.')
    if (third && exposed(x, 'rd') && !scoreFromTop(x, third)) {
      if (isAgenda(third) && !isAgenda(second)) return skip
      if (isAgenda(second) && !isAgenda(third) && !scoreFromTop(x, second) && room >= 0)
        return plan(9, 'Draw the exposed agenda and leave a non-agenda on top.')
    }
    if (isAgenda(second) && hand.some(isAgenda) && pressure(x) > 0) return skip
    if (room === 0 && !isAgenda(second) && value(x, second, hand) >= 10)
      return plan(8, 'Draw a card that can fix the hand this turn.')
  }
  if (start && room < count) return skip
  if (room < count || c.deck <= 5) {
    const pool = remainingDeck(v)
    if (pool) {
      const agendas = Object.entries(pool).reduce((n, [id, copies]) => n + (cards[id].type === 'agenda' ? copies : 0), 0)
      if (c.deck <= count + 2 || (room < count && (c.hand.some(isAgenda) || !c.clicks) &&
          agendas * (3 + pressure(x)) >= c.deck)) return skip
    }
  }
  return plan(5, 'Refill HQ while leaving room for the next compulsory draw.')
}

// An optional HQ shuffle can keep any number of cards. Re-evaluate the
// remaining hand after each pick so the last copy of a tool stays useful.
function shuffleSurplus(x: Context, f: Face) {
  const { corp, pickProgress } = x.v
  const hand = corp.hand.filter(t => !pickProgress?.picked.includes(t.uid))
  const rest = hand.filter(t => t.uid !== f.uid)
  const refill = !corp.deck && hand.length === corp.hand.length
  const surplus = isAgenda(f) && (rest.some(isAgenda) || x.roots.some(isAgenda))
  // Keep options for the remaining clicks. Only the end-turn hand is capped.
  if (!refill && !surplus && hand.length <= corp.handSize + corp.clicks) return skip
  const lost = finish(x, hand) - finish(x, rest)
  if (lost > 0 && !refill) return skip
  const hint = cardHints[f.id!]
  const payoff = !isAgenda(f) && !has(rest, f.id!) &&
    (hint?.protectedRemotePayoff === 'advancement' || (hint?.tagDamage && x.m.corpStyle?.punish))
  const rating = value(x, f, rest)
  return plan(24 - (payoff ? Math.max(rating, 8) : rating) - (lost > 0 ? 8 : 0),
    'Shuffle spare cards into R&D while keeping a scoring line and cover in HQ.')
}

export function research(x: Context, a: Action) {
  if (x.v.focus?.id === 'next_big_thing' && a.pickPurpose === 'recycle' && a.card) {
    const f = x.face(a.card)
    if (f && x.v.corp.hand.includes(f)) return shuffleSurplus(x, f)
  }
  const hint = cardHints[x.v.focus?.id ?? '']
  if (a.pickPurpose === 'draw') {
    const amount = drawCount(x, a)
    if (amount !== undefined) return plan(amount, 'Draw for the bonus or refill HQ while preserving the next mandatory draw.')
    if (a.answer && (hint?.optionalStartDraw || hint?.optionalDraw))
      return draw(x, hint.optionalDraw ?? 1, !!hint.optionalStartDraw)
  }
  if (!a.deckPosition || !a.id) return
  const f = { id: a.id, uid: a.card ?? a.key }
  if (a.pickPurpose === 'order') return order(x, f)
  if (a.pickPurpose === 'trash' && hint?.optionalStartFilter) return filter(x, a, f)
  if (a.pickPurpose === 'trash' && !x.v.focus)
    return plan(isAgenda(f) && !safeArchives(x) ? -40 : -value(x, f, x.v.corp.hand), 'Trash the least useful card from R&D.')
  if (a.pickPurpose === 'recover')
    return plan(value(x, f, x.v.corp.hand), 'Add the missing card to HQ.')
}
