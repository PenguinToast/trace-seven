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
import { centralDanger, centralExposure } from './centralAccess.ts'
import { breaksFundedFinish } from './horizon.ts'
import { drawCount } from './drawCount.ts'
import { nextScore } from './recycling.ts'
import { agendaRoom, defaultServer, findScoringLine, lethalScore, scoringPoints } from './scoring.ts'
import { lethalTagDamage } from './tactics.ts'

const printed = (id: string, i: number): Face => ({ id, uid: 'look-' + i })

export function moveTopAgenda(x: Context) {
  const { corp } = x.v
  const top = x.rd?.[0]
  if (!top || cards[top].type !== 'agenda' || corp.hand.length >= corp.handSize || corp.deck <= 1) return
  const next = { ...corp, deck: corp.deck - 1, hand: corp.hand.concat(printed(top, 0)) }
  const relief = centralDanger(x) - centralDanger({ ...x, rd: x.rd!.slice(1), v: { ...x.v, corp: next } })
  if (relief >= 0.15) return plan(13, 'Move the known agenda off R&D while HQ is safer.')
  if (relief <= -0.15 && corp.clicks === 1) return skip
}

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

// Count known positions first. Any remaining copies that cannot fit
// below the draw must land in HQ, regardless of their order.
function guaranteedCards(x: Context, count: number) {
  const top = x.rd ?? []
  const known = top.slice(0, count).filter(Boolean)
  const outside = x.v.corp.deck - count - top.slice(count).filter(Boolean).length
  // With the ordinary three-copy limit a larger unseen tail can hide
  // any one print. Avoid recounting the deck on every action menu.
  if (known.length === count || outside >= 3 || outside < 0) return known
  const pool = remainingDeck(x.v)
  if (!pool) return known
  for (const id of top) {
    if (!id) continue
    if (!pool[id]) return known
    pool[id]--
  }
  for (const [id, copies] of Object.entries(pool))
    for (let n = outside; n < copies; n++) known.push(id)
  return known
}

// Require a finish with the clicks left after drawing.
export function winningDraw(x: Context, count: number, clicks: number) {
  const c = x.v.corp
  if (!x.skirmish || x.easy || clicks < 1 || count > c.deck) return false
  const ids = guaranteedCards(x, count)
  if (!ids.length) return false
  const corp = { ...c, clicks, deck: c.deck - count, hand: c.hand.concat(ids.map(printed)) }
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
  return plan(score - risk - value(x, f, hand), 'Keep a way to score or deal damage without putting agendas at risk in Archives.')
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
        return plan(9, 'Draw the vulnerable agenda and leave a non-agenda on top.')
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
  // All selected cards move together. Include earlier picks in R&D
  // and forget its order when comparing the two possible shuffles.
  if (!refill && isAgenda(f) && x.opponent?.list && remainingDeck(x.v) &&
      finish(x, rest) >= finish(x, hand)) {
    const danger = (keep: Face[]) => {
      const deck = corp.deck + corp.hand.length - keep.length
      return centralDanger({ ...x, rd: undefined, v: { ...x.v, corp: { ...corp, hand: keep, deck } } })
    }
    const relief = danger(hand) - danger(rest)
    if (relief >= 0.15) return plan(36 + relief, 'Shuffle a winning steal out of HQ while R&D is safer.')
    if (relief <= -0.15) return skip
  }
  if (!refill && surplus && breaksFundedFinish(x, hand, f)) return skip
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

// Let Them Dream can bury a prize without shuffling it into the
// Runner's next R&D accesses. Search by remaining print counts;
// recheck the actual copy when it's offered and again after the reveal.
function dreamTarget(x: Context, f: Face) {
  const { corp: c, runner: r } = x.v
  const archive = c.discard.find(t => t.uid === f.uid)
  const inHQ = c.hand.find(t => t.uid === f.uid)
  const points = stealValue(f.id!, !!archive)
  const bottom = (score: number) => ({ score, destination: 'bottom' })
  if (inHQ) {
    const rest = c.hand.filter(t => t !== inHQ)
    if (finish(x, rest) < finish(x, c.hand)) return bottom(-1)
    const risk = centralExposure(x, 'hq')
    // The bottomed copy is outside the random R&D window. Keep it
    // accounted for while estimating what remains reachable.
    const corp = { ...c, hand: rest, other: c.other.concat(inHQ) }
    const saved = centralDanger(x) - centralDanger({ ...x, v: { ...x.v, corp } })
    if (saved < 0) return bottom(-1)
    if (saved > 0) return bottom(30 + saved + points / 100)
    // A long agenda that can't reach a score next turn gives the
    // Runner several turns to find it. Don't keep it just because
    // it is the only one, especially when it gives up three points.
    if (points >= 3 && left(f) > c.clicks + 2 && risk.hit >= 0.5 && c.deck > 3)
      return bottom(10 + points)
    return bottom(rest.some(isAgenda) && risk.hit > 0 ? 10 + points : -1)
  }
  const hand = c.hand.concat(f), discard = c.discard.filter(t => t !== archive)
  const corp = { ...c, hand, discard, deck: c.deck - Number(!archive) }
  const next = { ...x, rd: archive ? x.rd : undefined, v: { ...x.v, phase: 'action' as const, corp } }
  const take = (score: number) => ({ score, destination: 'hq' })
  if (c.clicks && winningHand(next) && !winningHand({ ...x, v: { ...x.v, phase: 'action' } }))
    return take(100)
  if (corp.deck && c.clicks && findScoringLine(next, defaultServer, f, true))
    return take(40 + scoringPoints(next, f))
  // Taking the last card without winning can cost the mandatory draw.
  const safe = corp.deck > 0 && hand.length <= c.handSize + c.clicks &&
    centralDanger(next) <= centralDanger(x)
  const score = safe ? nextScore(next, hand, discard) : 0
  const gain = score ? score - nextScore(x, c.hand, c.discard) : 0
  if (gain > 0 && c.points + score >= c.goal) return take(39)
  // HQ can be a waypoint. Before burying the winning points,
  // check if the remaining clicks can put them behind funded ice.
  if (corp.deck && c.clicks && c.points + scoringPoints(next, f) >= c.goal &&
      !x.roots.some(isAgenda) && next.v.servers.some(s =>
        remote(s) && s.ice.length && s.root.every(t => spec(t).type === 'upgrade') &&
        agendaRoom(next, s, f).score >= 10))
    return take(38 - left(f) / 10)
  if (gain > 0) return take(20 + gain)
  if (archive) return bottom(15 + points + (points >= r.goal - r.points ? 20 : 0))
  if (safe && !c.hand.some(isAgenda) && !x.roots.some(isAgenda) &&
      centralExposure(next, 'hq').hit <= centralExposure(x, 'rd').hit)
    return take(8 + points / Math.max(1, left(f)))
  return bottom(2 + points)
}

function dream(x: Context, a: Action) {
  const { v } = x, c = v.corp
  const reason = 'Find a safe scoring target or put a vulnerable agenda on the bottom of R&D.'
  if (v.focus?.id === 'let_them_dream' && c.scored.some(f => f.uid === v.focus?.uid)) {
    if (a.pickPurpose === 'targetServer') {
      if (a.mode === 'decline') return plan(0, reason)
      const pool = a.mode === 'rd' && remainingDeck(v)
      const options = a.mode === 'hq' ? c.hand : a.mode === 'archives' ? c.discard :
        pool ? Object.keys(pool).filter(id => pool[id]).map(printed) : []
      return plan(Math.max(a.mode === 'rd' && !pool && c.deck ? 1 : -1,
        ...options.filter(isAgenda).map(f => dreamTarget(x, f).score)), reason)
    }
    if (a.kind === 'select' && a.id && cards[a.id].type === 'agenda')
      return plan(dreamTarget(x, x.face(a.card) ?? { id: a.id, uid: a.card! }).score, reason)
  }
  if (v.focus && isAgenda(v.focus) && (a.mode === 'hq' || a.mode === 'bottom') &&
      v.actions.some(t => t.mode === 'bottom') && v.actions.some(t => t.mode === 'hq'))
    return plan(a.mode === dreamTarget(x, v.focus).destination ? 15 : -1, reason)
}

// Sprint and other forced shuffles can strip the last scoring target
// from a closed HQ. Earlier picks are still in hand until the group moves.
function keepTarget(x: Context, a: Action) {
  if (a.pickPurpose !== 'recycle' || !a.id || cards[a.id].type !== 'agenda' ||
      x.v.actions.some(t => t.mode === 'decline') || x.roots.some(isAgenda)) return
  const hand = x.v.corp.hand.filter(f => !x.v.pickProgress?.picked.includes(f.uid))
  if (hand.some(f => f.uid === a.card) && hand.filter(isAgenda).length === 1 &&
      !centralExposure(x, 'hq').hit)
    return plan(-2, 'Keep a scoring target in protected HQ.')
}

export function research(x: Context, a: Action) {
  if (x.v.focus?.id === 'next_big_thing' && a.pickPurpose === 'recycle' && a.card) {
    const f = x.face(a.card)
    if (f && x.v.corp.hand.includes(f)) return shuffleSurplus(x, f)
  }
  if (x.v.active === 'corp' && x.opponent?.list) {
    const result = dream(x, a) ?? keepTarget(x, a)
    if (result) return result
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
