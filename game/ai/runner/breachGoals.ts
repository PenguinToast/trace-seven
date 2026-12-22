import { cards } from '../../catalog.ts'
import { hasServerStealTax, hasRootRezzes, rootRezzes, serverStealTax } from '../serverSteal.ts'
import { baseDesign } from '../../reboot.ts'
import { advanceable, cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { scout } from '../opponent.ts'
import { accessObservations, uncertainPile } from './accessObservations.ts'
import { trashQuote } from './accessResult.ts'
import { projectRun } from './passage.ts'
import type { Context } from '../context.ts'
import { stealGrip } from '../historicalDamage.ts'
import { counters, isAgenda, remote, stealValue } from '../shared.ts'
import { endDamage } from './boundary.ts'
import { accessWidth, unknownAgendaHit } from './closing.ts'
import { urgency } from './contest.ts'
import { remoteDenial } from './denial.ts'
import { archiveHazard, archivesDamage, availableDraws } from './grinder.ts'
import { centralPrizes } from './prizes.ts'
import { scoreWindow } from './scoreWindow.ts'
import {
  accessDamage, afterSteal, ambushBuffer, canRecover, clicksToClear, facingBangun, installedTrashDamage, limitedSteals, localGripFee,
  paySteal, responseRisk, runnerPointTax, scoreDamage, stealDamage, stealFee, tagDamage, trashPoints, upgradeDamage, valuable, type StealBudget,
} from './targets.ts'

export type Receipt = {
  p: number; value: number; win?: boolean; steal?: boolean
  uncontested?: number; incentive?: number
  /** Available after this access and known remaining damage. */
  left?: { cash: number; hand: number; clicks: number }
}

export const winningValue = 48

export type BreachValue = {
  receipts: Receipt[]
  value: number; steal: number; win: number; deny: number; fatal: number
  /** No possible lethal access identified, even on a low-probability miss. */
  publicDamage?: number
  unresolved?: true
  safe: boolean
  /** Nothing at access needs to be resolved before forecasting another run. */
  continue: boolean

}
export type BreachGoal = {
  ready: number; agenda: number; denial: number; max: number
  /** A scoring race or a known card worth paying to remove. */
  objective?: 'score' | 'trash'
  /** Grip reserve before paying for one of the possible steals. */
  buffer: number
  samples: (budget: StealBudget, look?: boolean) => ReturnType<typeof accessObservations>
  prevents: (id: string) => number
  evaluate: (arrival: Context, budget: StealBudget) => BreachValue
}

type Prize = { blind: boolean; id: string; p: number; wins: boolean; deny: number; value: number }
const miss: Receipt = { p: 1, value: 0 }
const zero: BreachValue = { receipts: [miss], value: 0, steal: 0, win: 0, deny: 0, fatal: 0, safe: true, continue: false }

// A safe breach may still be a bad place to finish the line. Temporary
// money expires before retaliation and stolen points can enable it.
export function survivesReply(a: Context, hand: number, cash: number, clicks: number, points: number) {
  if (hand < 0) return false
  const { runner, corp } = a.v
  const level = Math.max(corp.points, points)
  cash = Math.max(0, cash)
  const tags = runner.tags ?? 0
  const hit = tags && tagDamage(a, tags)
  let drawn = 0
  if (hit > Math.min(hand, runner.handSize)) {
    const clear = clicksToClear(tags, cash)
    if (clear > clicks) {
      drawn = hit - hand
      if (runner.handSize < hit || drawn > Math.min(clicks, runner.deck, availableDraws(a))) return false
      hand += drawn
      clicks -= drawn
    } else {
      cash = Math.max(0, cash - 2 * tags)
      clicks -= clear
    }
  }
  return !responseRisk(a, Math.min(hand, runner.handSize), cash, level) ||
    clicks > 0 && canRecover(a, hand, cash, clicks, Math.min(runner.deck, availableDraws(a)) - drawn, level)
}

export function accountForReveals(x: Context, held = x.opponent?.held): Context {
  return { ...x, opponent: scout(x.v, x.m.shown, x.opponent?.list, held) }
}

// An exposed card remains facedown. That copy can no longer be
// drawn from the unknown inventory.
export function knownBoard(x: Context): Context {
  const exposed = (f: Face) => !f.id && !!f.seenId
  const has = (s: Server) => s.root.some(exposed) || s.ice.some(exposed)
  if (!x.v.servers.some(has) && !x.v.corp.discard.some(exposed)) return x
  const name = (f: Face) => exposed(f) ? { ...f, id: f.seenId } : f
  const servers = x.v.servers.map(s => has(s) ? { ...s, root: s.root.map(name), ice: s.ice.map(name) } : s)
  const corp = { ...x.v.corp, discard: x.v.corp.discard.map(name) }
  return accountForReveals(projectRun(x, { ...x.v, servers, corp }))
}

// A single observation prices multiple servers and ways to run them. The
// unlocated copies are shared, but the score forecast and access budget vary.
type Copies = { id: string; n: number }
function alternatives(other: Copies[]) {
  const others = other.reduce((a, t) => a + t.n, 0)
  const possibleAmbush = other.filter(({ id }) => cardHints[id]?.accessDamage ||
    cardHints[id]?.optional?.kind === 'ambush' || ['project_junebug', 'edge_of_world'].includes(baseDesign(id)))
  return { other, others, possibleAmbush }
}
type Opponent = NonNullable<Context['opponent']>
const inventories = new WeakMap<Opponent, ReturnType<typeof inventoryFor>>()
function inventoryFor(o: Opponent, known: string[]) {
  const available: Copies[] = [], central: [string, number][] = [], other: Copies[] = []
  for (const id of Object.keys(o.list!)) {
    let n = o.possible(id)
    for (const located of known) if (located === id) n--
    if (n <= 0) continue
    const row = { id, n }
    available.push(row)
    if (cards[id].type === 'agenda') central.push([id, n])
    else other.push(row)
  }
  const room = other.filter(t => cards[t.id].type === 'asset' || cards[t.id].type === 'upgrade')
  return { known, available, central, pile: alternatives(other), room: alternatives(room),
    advanced: alternatives(room.filter(t => advanceable.has(t.id))) }
}
function inventoryAt(o: Opponent, x: Context) {
  const known = [...o.held ?? [], ...x.rd ?? [], ...x.turnSetup?.displacedHQ ?? []]
  const prior = inventories.get(o)
  if (prior && prior.known.length === known.length && known.every((id, i) => prior.known[i] === id)) return prior
  const inventory = inventoryFor(o, known)
  inventories.set(o, inventory)
  return inventory
}

// Establish location priors once, from the acting seat. In particular,
// a world that gets through the ice doesn't get to select its own prize.
export function breachGoal(x: Context, entry: Server, via = '', ignoreTrash?: string): BreachGoal | undefined {
  const knownPosition = knownBoard(x)
  if (knownPosition !== x) {
    x = knownPosition
    entry = x.server(entry.id)!
  }
  const hint = cardHints[via]
  if (!x.opponent?.list || hint?.skipsCentralAccess || hint?.bottomAccess || hint?.matchCostLimit) return
  const s = hint?.alternateAccess ? x.server(hint.alternateAccess.breach)! : entry
  const { runner, corp } = x.v, room = remote(s), archives = s.id === 'archives'
  const forecast = scoreWindow(x, s), o = x.opponent
  const hidden = s.root.filter(f => !f.id && !f.seenId)
  const slot = s.root.find(isAgenda) ?? hidden.find(f => counters(f)) ?? hidden[0]
  const placed = room ? counters(slot) : 0
  const pool = inventoryAt(o, x)
  const { other, others, possibleAmbush } = !room ? pool.pile : placed ? pool.advanced : pool.room
  const inventory = room ? forecast.inventory ?? [] : pool.central
  const total = inventory.reduce((a, [, n]) => a + n, 0)
  const exposed = archives ? corp.discard.map(f => f.id) : s.id === 'hq' ? o.held ?? [] : x.rd ?? []
  const size = archives ? exposed.length : s.id === 'hq' ? corp.hand.length : corp.deck
  const extra = hidden.length - Number(room && !slot?.id)
  const locks = extra > 0 ? pool.available.filter(t => cardHints[t.id]?.serverReactions || hasServerStealTax(t.id)) : []
  // Unknown discards are often selected by the Corp rather than
  // sampled from R&D. Leave speculative Archives checks to ordinary play.
  const hit = !room && !archives && total ? unknownAgendaHit(x, s) : undefined
  const pointTax = runnerPointTax(x)
  const trash = s.root.filter(f => f.uid !== ignoreTrash && f.id && ['asset', 'upgrade'].includes(cards[f.id].type))
    .map(f => {
      const points = trashPoints(x, f), wins = runner.points + points >= runner.goal
      return { f, points, wins, value: wins ? winningValue : valuable(f.id!, true) + remoteDenial(x, s, f) }
    })
    .filter(t => t.value >= 7)
  // A revealed top (or a singleton HQ) can yield points on trash
  // without an install. Larger HQs still sample the hand randomly.
  const top = s.id === 'rd' || s.id === 'hq' && size === 1 ? exposed[0] : undefined
  const pilePrize = top && cardHints[top]?.pointsOnAccessTrash ? { uid: s.id + '-access', id: top } : undefined
  if (pilePrize) {
    const points = trashPoints(x, pilePrize), wins = runner.points + points >= runner.goal
    if (points > 0) trash.push({ f: pilePrize, points, wins, value: wins ? winningValue : 13 + points })
  }
  const grades = new Map<number, Prize[]>()
  function prizes(width: number) {
    const prev = grades.get(width)
    if (prev) return prev
    const rows: Prize[] = []
    function add(id: string, p: number, blind: boolean, points = 0, deny = 0) {
      if (!p) return
      const prize = stealValue(id, archives) - pointTax, wins = prize + runner.points >= runner.goal
      const value = wins ? winningValue : prize > 0 ? 13 + prize : 0
      rows.push({ id, p, blind, wins, deny, value: p * value + (wins ? 0 : urgency(points, 0)) })
    }
    if (room) {
      const uncertain = inventory.map(([id, n]) => {
        const t = forecast.candidates.find(c => c.id === id), ready = t?.ready ?? 0
        return { id, t, ready, rest: Math.max(0, forecast.agenda * n / total - ready) }
      })
      const residual = uncertain.reduce((n, t) => n + t.rest, 0)
      for (const { id, t, ready, rest } of uncertain) {
        // The timely mass already reflects the Corp's choice to stage
        // a score behind ice. Distribute only the remaining uncertainty.
        const p = ready + Math.max(0, forecast.agenda - forecast.ready) * rest / (residual || 1)
        add(id, p, true, ready * (t?.points ?? 0), t && t.points + corp.points >= corp.goal ? ready : 0)
      }
    } else {
      const visible = (s.id === 'rd' ? exposed.slice(0, width) : exposed)
        .filter((id): id is string => !!id && cards[id].type === 'agenda')
      // Price one payable prize. A second steal would need a fresh
      // budget and may be illegal even if both could be taken alone.
      const single = s.id === 'hq' ? width / Math.max(1, size) : 1
      for (const id of visible) add(id, single, false)
      const chance = hit?.(width) ?? 0
      for (const [id, n] of inventory) add(id, chance * n / total, true)
      rows.sort((a, b) => Number(a.blind) - Number(b.blind) || b.value / b.p - a.value / a.p)
    }
    grades.set(width, rows)
    return rows
  }
  const count = (a: Context, b: StealBudget) => room ? 1 : archives ? size :
    Math.min(size, accessWidth(a, entry, via, b, true))
  const opening = count(x, { credits: runner.credits, clicks: runner.clicks,
    hand: runner.hand.length, runCredits: 0, afterRun: 0 })
  const initial = prizes(opening)
  const widens = (f: Face) => {
    const rule = cardHints[f.id!]?.access
    return rule && (!rule.server || rule.server === s.id)
  }
  const expand = !room && !archives && [runner.identity, ...x.v.rig, ...runner.hand, ...runner.discard].some(widens)
  const possible = expand ? prizes(size) : initial
  const max = possible.filter(t => !t.blind).length >= 2 ? winningValue :
    Math.min(winningValue, possible.reduce((n, t) => n + t.value, 0))
  // Preparation needs a grip target even if the present budget could
  // not pay. On random multiaccess, reserve the largest possible hits.
  const exposedAt = (n: number) => s.id === 'rd' ? exposed.slice(0, n) : exposed
  function reserve(width: number, upgrades: Server) {
    const damage: number[] = []
    const after = scoreDamage(x) + afterSteal(x, 0, 0).damage
    for (const t of prizes(width)) {
      const access = archives ? 0 : accessDamage(x, t.id, room ? slot : undefined, s.id)
      const loss = access + stealGrip(t.id, upgrades) + localGripFee(upgrades) + (t.wins ? 0 : stealDamage(x, t.id) + after)
      const copies = t.blind && width > 1 ? inventory.find(([id]) => id === t.id)?.[1] ?? 1 : 1
      if (loss) for (let k = 0; k < Math.min(width, copies); k++) damage.push(loss)
    }
    const revealed = exposedAt(width)
    if (!room && !archives) for (const id of revealed) {
      if (id && cards[id].type !== 'agenda') damage.push(accessDamage(x, id, undefined, s.id))
    }
    const unseen = room ? hidden.length : (s.id === 'hq' ? size : width) - revealed.filter(Boolean).length
    if (unseen) for (const { id, n } of possibleAmbush) {
      const loss = archives ? archiveHazard(id) : accessDamage(x, id, room ? slot : undefined, s.id)
      if (loss) for (let k = 0; k < Math.min(n, width, unseen); k++) damage.push(loss)
    }
    const combined = damage.sort((a, b) => b - a).slice(0, width).reduce((n, d) => n + d, 0)
    const fixed = upgradeDamage(x, upgrades, 0) + (archives ? archivesDamage(x) : 0) +
      (room && facingBangun(x.v) && slot?.id && !slot.facedown ? 2 : 0)
    return endDamage(x, via) + Math.max(fixed + combined, room ? ambushBuffer(x, upgrades) : 0)
  }
  const replies = hasRootRezzes(s) && rootRezzes(x, s, corp.credits)
  const buffer = replies ? Math.max(...replies.map(t => reserve(opening, t.site))) : reserve(opening, s)
  return {
    buffer, ready: forecast.ready, denial: forecast.wins,
    agenda: Math.min(1, initial.reduce((n, t) => n + t.p, 0)),
    max: Math.max(max, ...trash.map(t => t.value)),
    objective: forecast.wins || room && (forecast.agenda === 1 || s.root.some(isAgenda)) ||
      possible.some(t => !t.blind || t.wins) || trash.some(t => t.points > 0)
      ? 'score' : trash.length ? 'trash' : undefined,
    samples: (b, look) => accessObservations(x, s, look ? 1 : count(x, b), prizes(1),
      inventory.map(([id, n]) => ({ id, n })), other, look),
    prevents(id) {
      if (!room) return 0
      const t = forecast.candidates.find(c => c.id === id), mass = prizes(1).find(r => r.id === id)?.p
      return t && mass ? urgency(t.ready * t.points, 0) / mass : 0
    },
    evaluate(a, b) {
      // A facedown discard could remove the known card from HQ or
      // add a hazard to Archives. Wait for a new seat observation.
      if ((s.id === 'hq' || archives) && a.v.corp.hand.length !== corp.hand.length)
        return { ...zero, safe: false, unresolved: true }
      const out: BreachValue = { ...zero, receipts: [] }
      const width = count(a, b)
      if (uncertainPile(a, s, width)) return { ...zero, safe: false, unresolved: true }
      // The bank and rezzed defenses belong to this observed reply.
      // The prize distribution still comes from the opening belief.
      const site = a.server(s.id) ?? s
      const rows = prizes(width), fee = stealFee(a, placed, site)
      const seen = exposedAt(width)
      // An unchanged pile of fully identified inert cards can unlock
      // a later run. Don't carry through an unseen card or paid trash.
      const blind = room ? Number(!!hidden.length) : s.id === 'hq' ?
        width * (1 - seen.length / Math.max(1, size)) : width - seen.filter(Boolean).length
      out.continue = !site.root.length && (room || !width || !blind && seen.every(id => id &&
        !cardHints[id]?.accessEffect && cards[id].type !== 'agenda' && (archives || cards[id].trash == null)))
      if (width && out.continue) {
        // Even an already discarded asset can consume a first-access
        // trigger. Resolve an actual card before forecasting the next run.
        const { runner, corp } = a.v
        const listens = (f: Face) => !f.suppressed && !f.facedown &&
          (cardHints[f.id!]?.accessListener || archives && cardHints[f.id!]?.archivesListener)
        if (listens(runner.identity) || listens(corp.identity) ||
            [a.v.rig, runner.scored, corp.scored, corp.other, runner.other, a.roots].some(zone => zone.some(listens)))
          out.continue = false
      }
      const end = endDamage(a, via)
      // Unresolved steals cannot supply certain winning points, but
      // can enable a response. This also applies to unordered samples.
      const points = (prize: number, uncertain = false) =>
        uncertain ? runner.goal - 1 : runner.points + prize
      const upgrades = upgradeDamage(a, site, b.clicks), hazards = archives ? archivesDamage(x) : 0
      // The game ends on the first card, before a later reveal or
      // end-of-run trigger. Confirm payment from the access budget.
      if (pilePrize && width > 0 && runner.points + trashPoints(a, pilePrize) >= runner.goal &&
          trashQuote(a, pilePrize, b, width - 1, s.id))
        return { ...zero, win: 1, value: winningValue, receipts: [{ p: 1, win: true, value: winningValue }] }
      let grip = b.hand
      if (room) for (const f of site.root) {
        if (f.id && cards[f.id].type === 'asset') grip -= accessDamage(a, f.id, f, s.id)
      }
      out.publicDamage = b.hand - grip + upgrades + hazards
      if (grip < 0) return { ...zero, safe: false, fatal: 1 }
      const lock = locks.some(t => (cards[t.id].cost ?? 0) <= a.v.corp.credits)
      // Price a publicly ordered sequence with a single budget. Don't
      // count points beyond this breach by borrowing a future run.
      const ordered = !end && (archives || s.id === 'rd') && width > 1 && !site.root.length &&
        seen.filter(Boolean).length === width && rows.every(t => !blocked(a, site, t.id))
      if (ordered) {
        const visible = { ...a, rd: x.rd?.slice(0, width) }
        const take = centralPrizes(visible, entry, via, b)
        if (take && take.score <= -50) return { ...zero, safe: false, fatal: 1 }
        if (take?.prize) {
          const win = Number(runner.points + take.prize >= runner.goal)
          const left = take.remaining
          if (!win && left && !survivesReply(a, left.hand, left.credits + left.afterRun, left.clicks, points(take.prize))) return zero
          const value = win ? winningValue : 13 + take.prize
          return { ...zero, steal: 1, win, value, receipts: [{ p: 1, steal: true, win: !!win, value, incentive: win ? 0 : 13,
            left: left && { cash: left.credits + left.afterRun, hand: left.hand, clicks: left.clicks } }] }
        }
      }
      // A fully revealed HQ is still unordered. Budget the whole
      // breach even when every card in it is individually affordable.
      const minimum = width > 1 ? b.hand - (width === opening && !replies ? buffer : reserve(width, site)) : grip
      const multiple = width > 1 && (rows.length > 1 || rows[0]?.blind && total > 1) && !limitedSteals(a, site)
      if (minimum < 0) out.safe = false
      let paidKnown = 0, missKnown = 1
      for (const t of rows) {
        const damage = archives ? 0 : accessDamage(a, t.id, room ? slot : undefined, s.id)
        let left = grip - damage - (room && facingBangun(a.v) && slot?.id && !slot.facedown ? 2 : 0)
        if (left < 0) { out.fatal += t.p; continue }
        if (lock || blocked(a, site, t.id)) continue
        const paid = paySteal(a, { ...b, hand: left }, t.id, fee, site)
        if (!paid) continue
        const gripFee = stealGrip(t.id, site) + localGripFee(site)
        const leave = left - upgrades - hazards - end
        let remaining: Receipt['left']
        left -= gripFee
        if (left < 0) { if (leave < 0) out.fatal += t.p; continue }
        if (!t.wins) {
          const after = afterSteal(a, paid.clicks, paid.cash)
          left -= after.damage + stealDamage(a, t.id) + scoreDamage(a) + upgradeDamage(a, site, after.clicks) + hazards + end
          remaining = { cash: after.cash + b.afterRun, hand: left, clicks: after.clicks }
          if (left < 0) {
            // An extra steal cost may be declined. The other cards in
            // the root still have to be accessed either way.
            const optional = gripFee || fee || paid.clicks < b.clicks || cardHints[t.id]?.stealCost
            if (!optional || leave < 0) out.fatal += t.p
            continue
          }
          if (!(t.deny && forecast.wins >= 0.5) &&
              !survivesReply(a, Math.min(left, minimum), after.cash + b.afterRun, after.clicks,
                points(stealValue(t.id, archives) - pointTax, multiple))) continue
        }
        let w = t.p
        // Sampling without replacement can hit several revealed cards
        // in HQ. Count only the best payable one in such a sample.
        if (s.id === 'hq' && width > 1) {
          if (t.blind) w *= missKnown
          else {
            w = missKnown * width / (size - paidKnown++)
            missKnown -= w
          }
        }
        w = Math.min(w, 1 - out.steal)
        out.steal += w
        if (w) out.receipts.push({ p: w, steal: true, win: t.wins, value: t.value / t.p,
          incentive: t.wins || stealValue(t.id, archives) <= pointTax ? 0 : 13, left: remaining })
        if (t.wins) out.win += w
        out.deny += t.deny
      }
      if (blind > 0) {
        const miss = room ? 1 - forecast.agenda : Math.max(0, 1 - (hit?.(width) ?? 0))
        for (const { id, n } of possibleAmbush) {
          const rule = cardHints[id]?.optional
          const ambush = room && cards[id].type === 'upgrade' && rule?.kind === 'ambush' &&
            rule.cost <= a.v.corp.credits && !(rule.preventWithClicks && b.clicks)
          const damage = archives ? archiveHazard(id) : ambush ? rule.base ?? 0 :
            accessDamage(a, id, room ? slot : undefined, s.id)
          if (damage + upgrades + hazards + end > grip) {
            out.safe = false
            out.fatal += miss * n / others
          }
        }
      }
      if (!room && !archives) for (const id of seen) {
        if (id && cards[id].type !== 'agenda' && accessDamage(a, id, undefined, s.id) > grip)
          out.fatal += s.id === 'hq' ? width / size : 1
      }
      if (grip < hazards + upgrades + end) out.fatal = Math.max(out.fatal, 1 - out.win)
      out.fatal = Math.min(1, out.fatal)
      out.safe &&= !out.fatal
      if (out.steal < 1) out.receipts.push({ ...miss, p: 1 - out.steal,
        uncontested: Math.min(1, Math.max(0, forecast.wins - out.deny) / (1 - out.steal)),
        left: { cash: b.credits + b.afterRun, hand: minimum, clicks: b.clicks } })
      out.value = out.receipts.reduce((n, t) => n + t.p * t.value, 0)
      if (out.safe && trash.length) {
        const after = Math.min(minimum, grip - upgrades - hazards - end)
        for (const { f, points: gain, wins } of trash) {
          const left = f === pilePrize ? after : after - installedTrashDamage(a)
          if (left < 0 || f === pilePrize && (!width || wins)) continue
          const q = trashQuote(a, f, { ...b, hand: grip - upgrades - hazards }, 0, s.id)
          if (!q) continue
          if (wins) return { ...zero, win: 1, value: winningValue, receipts: [{ p: 1, win: true, value: winningValue }] }
          if (!out.steal && q.value > out.value &&
              survivesReply(a, left - q.gripCost, q.cash + b.afterRun, b.clicks, points(gain))) {
            out.value = q.value
            out.receipts = [{ p: 1, value: q.value, incentive: Math.max(0, q.value - gain),
              left: { cash: q.cash + b.afterRun, hand: left - q.gripCost, clicks: b.clicks } }]
          }
        }
      }
      return out
    },
  }
}

function blocked(a: Context, site: Server, id: string) {
  const h = cardHints[id]
  if (!remote(site) && (h?.psiToStealUninstalled && a.v.corp.credits > 0 ||
      h?.denyCentralSteal !== undefined && h.denyCentralSteal <= a.v.corp.credits)) return true
  return !!serverStealTax(site, 'copy') && !a.v.runner.scored.some(f => f.id === id)
}
