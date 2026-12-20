import { cardHints } from '../../registry.ts'
import { baseDesign } from '../../reboot.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceFee } from '../encounters.ts'
import { isAgenda, left, type Pick, remote, spec, stealValue } from '../shared.ts'
import { preparedRunner } from './accessBudget.ts'
import { canPayForIce, scoringDefense, serverDefense } from './defense.ts'
import { withIce } from './hqCover.ts'
import { drawSlot, pileValues, reply, windowExposure, type Reply } from './replyWindow.ts'
import { revealRisk } from './revealRisk.ts'
import { regularAgenda, scoreIncome } from './scoreSchedule.ts'
import { basicAdvanceAllowed, defaultServer, incomeOnAdvance, lethalScore } from './scoring.ts'
import { winningContest } from './contest.ts'
import { bankAction, startIncome } from './turnAssets.ts'

type Start = { pick: Pick; state: Context; room: Server; install: boolean }

// Stress a probe. Pay once, then carry the rezzed layer through
// the scoring turn instead of spending that money a second time.
function fundedLayer(x: Context, site: Server, card: Face) {
  const { covered, next } = withIce(x, site, card)
  const cost = site.ice.length + iceFee(next, card, covered)
  const ice = [...site.ice, { ...card, rezzed: true }]
  return { card, cost, room: { ...site, ice } }
}

// Keep the target and scoring room fixed. Ask whether a discretionary
// click on a central or on income changes the next *funded* score.
function* preparations(x: Context, room: Server, options: Pick[]): Generator<Start> {
  const c = x.v.corp
  const seen = new Set<string>()
  for (const pick of options) {
    const a = pick.action, f = x.face(a.card)
    const key = [a.kind, a.id, a.server].join('/')
    if (seen.has(key)) continue
    seen.add(key)
    if (a.kind === 'play' && (a.server === 'rd' || a.server === 'hq') && f && spec(f).type === 'ice') {
      if (!canPayForIce(x, f)) continue
      const cover = fundedLayer(x, x.server(a.server)!, f)
      if (c.credits >= cover.cost) {
        const corp = { ...c, credits: c.credits - cover.cost, clicks: c.clicks - 1,
          hand: c.hand.filter(t => t !== f) }
        const servers = x.v.servers.map(s => s.id === a.server ? cover.room : s)
        yield { pick, state: { ...x, v: { ...x.v, corp, servers } }, room, install: false }
      }
    }
    const state = bankAction(x, a, f)
    if (state) yield { pick, state, room, install: false }
  }
}

// A fixed three-reply horizon compares the same calendar turns. Allow
// one setup turn, basic income and known Seamless Launches. An immediate
// install that cannot finish on the next turn faces two remote contests.
function schedule(start: Start, target: Face) {
  const { state: x, room } = start, c = x.v.corp
  const launches = c.hand.filter(f => f.id === 'seamless_launch').slice(0, Math.floor(left(target) / 2))
  const moves = left(target) - launches.length
  const advances = Math.max(0, moves - 3)
  const finish = moves - advances
  const refund = incomeOnAdvance(x)
  const payout = startIncome(x)
  const rez = serverDefense(x, room, Infinity).paid
  const bill = room.ice.reduce((n, f) => n + (f.rezzed ? 0 : iceFee(x, f, room)), 0) +
    room.root.reduce((n, f) => n + (f.rezzed ? 0 : spec(f).cost ?? 0), 0)
  // Leave selective rezzes and consumable defenses to the tactical
  // search. A prepaid room must still protect against split runs.
  if (bill !== rez) return
  const paid = (f: Face) => ({ ...f, rezzed: true })
  const guarded = { ...room, root: room.root.map(paid), ice: room.ice.map(paid) }
  // Measure spending against banking every click. Each advance
  // costs a click and a credit. The scoring turn supplies three
  // fresh clicks, and any unused ones can replenish the pool.
  const cost = rez + 1 + 2 * advances - (advances ? refund : 0)
  const bank = c.credits + c.clicks
  const scoreCost = 2 * finish - 3 - (!advances && finish > launches.length ? refund : 0)
  const funded = c.clicks > advances && bank >= cost && bank - cost + payout >= scoreCost
  const install = funded || start.install ? 0 : 1
  const score = funded ? 1 : 2
  if ((!install && (c.clicks <= advances || bank < cost)) || bank + payout + (score - 1) * 3 < cost + scoreCost)
    return
  const unprobed = !install && score === 2 && bank - cost + rez + payout >= scoreCost
  const bonus = Number(target.id === 'melies_city_luxury_line')
  const afterAdvances = bank + payout + (score - 1) * 3 - cost - scoreCost
  // An on-score payout can't free a click spent earning the last
  // advancement credit. Méliès grants its extra click afterwards.
  const spare = Math.min(3 - finish, afterAdvances) + bonus
  const cash = [bank, payout + 3, 3]
  cash[install] -= cost
  cash[score] += scoreIncome(target) - scoreCost + bonus - 3
  cash[1] += cash[0]
  cash[2] += cash[1]
  return { install, score, cash, spare, advances, rez, guarded, launches, unprobed }
}

function forecast(start: Start, target: Face, values: Map<string, number>, later?: ReturnType<typeof fundedLayer>) {
  const line = schedule(start, target)
  if (!line) return
  const { state: x, room } = start, c = x.v.corp
  const { install, score, cash, advances, rez, guarded, launches, unprobed } = line
  // Compare defending first with the earliest affordable install
  // after scoring. It also consumes one click otherwise banked.
  const rebuild = later && cash.findIndex((credits, t) =>
    (t > score || (t === score && line.spare > 0)) && credits >= later.cost + 1)
  if (rebuild === -1) return
  const replies: Reply[] = []
  const discarded = new Set<Face>()
  let risk = 0
  const finish = c.points + spec(target).points! >= c.goal
  if (finish && (score > c.deck || score - install !== 1 ||
      !install && advances && c.credits + c.clicks - advances <= 1)) return
  for (let t = 0; t < (finish ? score : 3); t++) {
    const cover = rebuild !== undefined && t >= rebuild ? later : undefined
    const credits = cash[t] - (cover ? cover.cost + 1 : 0)
    const ready = preparedRunner(x, t)
    if (t >= install && t < score) {
      const guard = scoringDefense(ready, room, credits + rez)
      if (finish && winningContest(ready, room, target, guard, credits + rez)) return
      const contest = revealRisk(ready, room, target, guard, credits + rez, advances)
      // A second night gives the Runner another chance to draw an
      // answer. These are overlapping threats, not independent trials.
      const higher = Math.max(risk, contest)
      risk = higher + (1 - higher) * Math.min(risk, contest) / 2
    }
    const scored = t >= score
    const draws = Array.from({ length: t }, (_, i) => drawSlot(x, i))
    const used = scored ? launches : []
    const hand = c.hand.filter(f => f !== cover?.card && !discarded.has(f) &&
      !used.includes(f) && (t < install || f !== target)).concat(draws)
    // Treat excess blanks as discards. Unknown draws keep their share
    // of the unsampled R&D pool until their identity is observed.
    while (hand.length > c.handSize) {
      const i = hand.findIndex(f => c.hand.includes(f) && f !== later?.card && !isAgenda(f) && !launches.includes(f))
      if (i < 0) return
      discarded.add(hand.splice(i, 1)[0])
    }
    const corp = { ...c, hand, discard: c.discard.concat(used, [...discarded]), credits,
      deck: c.deck - draws.filter(f => f.id).length,
      scored: scored ? c.scored.concat(target) : c.scored,
      points: c.points + (scored ? spec(target).points! : 0) }
    const agenda = { ...target, counters: { advancement: advances } }
    const location = t < install ? room : scored ? guarded : { ...guarded, root: [...guarded.root, agenda] }
    const servers = x.v.servers.map(s => s.id === room.id ? location : s.id === cover?.room.id ? cover.room : s)
    const state = { ...ready, v: { ...ready.v, corp, servers }, rd: x.rd?.slice(t),
      server: (id?: string) => servers.find(s => s.id === id), roots: servers.flatMap(s => s.root) }
    replies.push(reply(state, t))
    if (finish && (replies[t].win || t < install && replies[t].attacks.some(a => a.hq))) return
  }
  const exposure = windowExposure(replies, values)
  const win = Math.max(...replies.map(r => r.win))
  const points = spec(target).points!
  // A probe that costs the Corp the score also costs the Runner a
  // run. Don't give waiting full credit for a merely possible delay.
  const delay = (score - 1) * points * (unprobed ? 0.125 : 0.25)
  const disclosed = advances || (score - install > 1 && !unprobed)
  const remoteLoss = risk * (points + stealValue(target.id!)) * (disclosed ? 1 : 0.65)
  const costOfLine = exposure.points + c.goal * win + delay + remoteLoss
  const cover = later && { server: later.room.id, ice: later.card.id }
  return { action: start.pick.action.key, agenda: target.id, room: room.id, install, score, rez,
    rebuild, cover, risk, replies, exposure, win, delay, remoteLoss, cost: costOfLine }
}

export type NextWindow = NonNullable<ReturnType<typeof forecast>>

// The winning agenda can wait in HQ while we buy or build a room.
// Compare legal first clicks on the same budget and charge the full
// rez before scoring. Intervening replies must leave both the target
// and the game safe. A forfeited point can invalidate the entire line.
function secureFinish(x: Context, best: Pick, options: Pick[], trace?: NextWindow[]) {
  const { corp: c } = x.v
  if (!x.opponent?.list || !c.deck || best.score >= 15 || x.m.cannotScore || x.roots.some(isAgenda)) return
  const targets = c.hand.filter(f => isAgenda(f) && c.points + spec(f).points! >= c.goal &&
    regularAgenda(f) && basicAdvanceAllowed(x, f))
  if (!targets.length) return
  if (x.v.rig.some(t => !t.suppressed && !t.facedown && baseDesign(t.id!) === 'the_black_file') ||
      x.v.runner.other.some(t => t.otherZone !== 'removed' && cardHints[t.id!]?.drainOnAdvance)) return
  const values = pileValues(x)
  if (!values) return
  const rooms = x.v.servers.filter(s => remote(s) && s.root.every(f => spec(f).type === 'upgrade'))
  const starts: Start[] = []
  for (const room of rooms) if (room.ice.length) starts.push(...preparations(x, room, options))
  for (const pick of options) {
    const a = pick.action, f = x.face(a.card)
    const room = a.server === 'new' ? defaultServer : rooms.find(s => s.id === a.server)
    if (a.kind !== 'play' || !room || !f) continue
    if (room.ice.length && targets.includes(f)) starts.push({ pick, room, state: x, install: true })
    if (spec(f).type === 'ice') {
      const { next, covered } = withIce(x, room, f)
      starts.push({ pick, room: covered, state: next, install: false })
    }
  }
  starts.sort((a, b) => Number(b.install) - Number(a.install) || b.pick.score - a.pick.score)
  let staged: Pick | undefined
  for (const start of starts.slice(0, 12)) {
    if (cardHints[start.pick.action.id!]?.forfeitToRez ||
        start.state.v.servers.some(s => s.ice.some(t => !t.rezzed && cardHints[t.id!]?.forfeitToRez))) continue
    for (const target of targets) {
      if (start.install && start.pick.action.card !== target.uid) continue
      const line = forecast(start, target, values)
      if (!line || line.risk) continue
      trace?.push(line)
      const pick = { action: start.pick.action, score: Math.max(14, best.score),
        reason: line.score === 1 ? 'Keep the remote funded and finish this agenda on your next turn.'
          : 'Protect a remote before installing an agenda. Keep credits available to rez this ice.' }
      if (line.score === 1) return pick
      staged ??= pick
    }
  }
  return staged
}

export function nextWindow(x: Context, best: Pick, options: Pick[], trace?: NextWindow[]): Pick {
  const win = secureFinish(x, best, options, trace)
  if (win) return win
  const c = x.v.corp, a = best.action
  if (!x.opponent?.list || !c.scored.some(isAgenda) || c.deck <= 3 || x.m.cannotScore ||
      x.roots.some(isAgenda) || a.kind !== 'play' || best.install || best.score >= 15) return best
  const room = x.server(a.server), f = x.face(a.card)
  if (!room || !remote(room) || !room.ice.length || room.root.some(t => spec(t).type !== 'upgrade') || !f) return best
  const install = isAgenda(f)
  if (!install && spec(f).type !== 'ice') return best
  const held = c.hand.filter(isAgenda)
  const target = install ? f : held.length === 1 ? held[0] : undefined
  // Extra draws, damage and repeatable advance income change the
  // next reply. Preserve the card-specific tactical evaluations.
  if (!target || !regularAgenda(target) || target.id === 'midnight_3_arcology' ||
      target.id === 'sacrifice_zone_expansion' || cardHints[target.id!]?.scoreDamage ||
      c.points + spec(target).points! >= c.goal || lethalScore(x, target, c.credits)) return best
  const values = pileValues(x)
  if (!values) return best
  // Losing the only agenda while banking in HQ also forfeits the
  // score. A duplicate lets the Corp try again.
  if (held.length === 1) values.set(target.uid, stealValue(target.id!) + spec(target).points!)
  const placed = install ? undefined : withIce(x, room, f)
  const initial = { pick: best, state: placed?.next ?? x, room: placed?.covered ?? room, install }
  const current = forecast(initial, target, values)
  if (!current) return best
  trace?.push(current)
  let pick = best, cost = current.cost - 0.2
  const optionsByGrade = [...options].sort((a, b) => b.score - a.score)
  let tried = 0
  for (const start of preparations(x, room, optionsByGrade)) {
    if (++tried > 6) break
    const line = forecast(start, target, values)
    if (!line) continue
    trace?.push(line)
    // Don't trade a closed scoring window for a winning remote
    // steal solely to stop a speculative attack several turns away.
    if (x.v.runner.points + stealValue(target.id!) >= x.v.runner.goal &&
        line.risk > Math.max(current.risk, current.replies[0].win)) continue
    if (line.cost >= cost || line.risk >= 0.99 || line.replies[0].win > current.replies[0].win + 0.02 ||
        line.win > current.win + 0.05 || line.risk > current.risk + 0.1) continue
    pick = start.pick
    cost = line.cost
  }
  if (pick === best) return best
  const site = pick.action.server
  if (site === 'rd' || site === 'hq') {
    const card = initial.state.v.corp.hand.find(t => t.id === pick.action.id)
    if (card) {
      const delayed = forecast(initial, target, values, fundedLayer(initial.state, x.server(site)!, card))
      if (delayed) {
        trace?.push(delayed)
        if (delayed.cost <= cost + 0.2) return best
      }
    }
  }
  return { ...pick, score: best.score,
    reason: 'Protect the agendas the Runner could reach before and after the next score.' }
}
