import { cards } from '../../catalog.ts'
import { baseDesign } from '../../reboot.ts'
import { advanceable, cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { context, type Context } from '../context.ts'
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
  accessDamage, afterSteal, ambushBuffer, canRecover, clicksToClear, facingBangun, installedTrashDamage, limitedSteals,
  paySteal, responseRisk, scoreDamage, stealDamage, stealFee, tagDamage, trashCredits, upgradeDamage, valuable, type StealBudget,
} from './targets.ts'

export type BreachValue = {
  value: number; steal: number; win: number; deny: number; fatal: number
  /** No possible lethal access identified, even on a low-probability miss. */
  safe: boolean
  /** Nothing at access needs to be resolved before forecasting another run. */
  continue: boolean
  /** A budget available regardless of which single central card turns up.
   * Revisit neither the sampled pile nor its prize in this projection. */
  through?: StealBudget
}
export type BreachGoal = {
  ready: number; agenda: number; denial: number; max: number
  /** Grip reserve before paying for one of the possible steals. */
  buffer: number
  evaluate: (arrival: Context, budget: StealBudget, priorSteal?: boolean) => BreachValue
}

type Prize = { blind: boolean; id: string; p: number; wins: boolean; deny: number; value: number }
const zero: BreachValue = { value: 0, steal: 0, win: 0, deny: 0, fatal: 0, safe: true, continue: false }

// A safe breach may still be a bad place to finish the line. Temporary
// money expires before retaliation and stolen points can enable it.
function survivesReply(a: Context, hand: number, cash: number, clicks: number, points: number) {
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

// An exposed card remains facedown. Its name is public to this seat,
// and that copy can no longer be drawn from the unknown inventory.
export function knownRoots(x: Context): Context {
  const exposed = (f: Face) => !f.id && !!f.seenId
  if (!x.roots.some(exposed)) return x
  const servers = x.v.servers.map(s => s.root.some(exposed) ?
    { ...s, root: s.root.map(f => exposed(f) ? { ...f, id: f.seenId } : f) } : s)
  const publicView = context({ ...x.v, servers }, 'hard', x.m, x.opponent?.list, x.skirmish)
  return { ...x, ...publicView, rd: x.rd }
}

// Establish location priors once, from the acting seat. In particular,
// a world that gets through the ice doesn't get to select its own prize.
export function breachGoal(x: Context, entry: Server, via = ''): BreachGoal | undefined {
  const knownPosition = knownRoots(x)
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
  const known = [...o.held ?? [], ...x.rd ?? []]
  const available = Object.keys(o.list!).map(id =>
    ({ id, n: o.possible(id) - known.filter(t => t === id).length })).filter(t => t.n > 0)
  const other = available.filter(t => cards[t.id].type !== 'agenda' && (!room ||
    ['asset', 'upgrade'].includes(cards[t.id].type) && (!placed || advanceable.has(t.id))))
  const others = other.reduce((a, t) => a + t.n, 0)
  const inventory = room ? forecast.inventory ?? [] :
    available.filter(t => cards[t.id].type === 'agenda').map(t => [t.id, t.n] as const)
  const total = inventory.reduce((a, [, n]) => a + n, 0)
  const exposed = archives ? corp.discard.map(f => f.id) : s.id === 'hq' ? o.held ?? [] : x.rd ?? []
  const size = archives ? exposed.length : s.id === 'hq' ? corp.hand.length : corp.deck
  const extra = hidden.length - Number(room && !slot?.id)
  const locks = extra > 0 ? available.filter(t => cardHints[t.id]?.serverReactions || stealLocks.has(baseDesign(t.id))) : []
  const possibleAmbush = other.filter(({ id }) => cardHints[id]?.accessDamage ||
    cardHints[id]?.optional?.kind === 'ambush' || ['project_junebug', 'edge_of_world'].includes(baseDesign(id)))
  // Unknown discards are often selected by the Corp rather than
  // sampled from R&D. Leave speculative Archives checks to ordinary play.
  const hit = !room && !archives && total ? unknownAgendaHit(x, s) : undefined
  const trash = s.root.filter(f => f.id && ['asset', 'upgrade'].includes(cards[f.id].type))
    .map(f => ({ f, cost: cards[f.id!].trash ?? Infinity, value: valuable(f.id!, true) + remoteDenial(x, s, f) }))
    .filter(t => t.value >= 7)
  const grades = new Map<number, Prize[]>()
  function prizes(width: number) {
    const prev = grades.get(width)
    if (prev) return prev
    const rows: Prize[] = []
    function add(id: string, p: number, blind: boolean, points = 0, deny = 0) {
      if (!p) return
      const prize = stealValue(id, archives), wins = prize + runner.points >= runner.goal
      const value = wins ? 48 : prize ? 13 + prize : 0
      // Closing a game on a random single is a weaker reason to spend
      // the bank than reaching known points or widening the breach.
      const weight = blind && !room && width === 1 ? 12.5 / 48 : 1
      rows.push({ id, p, blind, wins, deny, value: weight * p * value + (wins ? 0 : urgency(points, deny)) })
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
  const max = possible.filter(t => !t.blind).length >= 2 ? 48 :
    Math.min(48, possible.reduce((n, t) => n + t.value, 0))
  const upgrades = readyUpgrades(s, x)
  // Preparation needs a grip target even if the present budget could
  // not pay. On random multiaccess, reserve the largest possible hits.
  const exposedAt = (n: number) => s.id === 'rd' ? exposed.slice(0, n) : exposed
  function reserve(width: number) {
    const damage: number[] = []
    const after = scoreDamage(x) + afterSteal(x, 0, 0).damage
    for (const t of prizes(width)) {
      const access = archives ? 0 : accessDamage(x, t.id, room ? slot : undefined, s.id)
      const loss = access + stealGrip(t.id, upgrades) + (t.wins ? 0 : stealDamage(x, t.id) + after)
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
  const buffer = reserve(opening)
  let carryCards: string[] | undefined
  return {
    buffer, ready: forecast.ready, denial: forecast.wins,
    agenda: Math.min(1, initial.reduce((n, t) => n + t.p, 0)),
    max: Math.max(max, ...trash.map(t => t.value)),
    evaluate(a, b, priorSteal) {
      // A facedown discard could remove the known card from HQ or
      // add a hazard to Archives. Wait for a new seat observation.
      if ((s.id === 'hq' || archives) && a.v.corp.hand.length !== corp.hand.length)
        return { ...zero, safe: false }
      const out = { ...zero }
      const width = count(a, b)
      // Only the bank and the tools at access change. Never use a
      // speculative reveal from a world as an observed root.
      const site = readyUpgrades(s, a)
      const rows = prizes(width), fee = stealFee(a, placed, site)
      const seen = exposedAt(width)
      // An unchanged pile of fully identified inert cards can unlock
      // a later run. Don't carry through an unseen card or paid trash.
      const blind = room ? Number(!!hidden.length) : s.id === 'hq' ?
        width * (1 - seen.length / Math.max(1, size)) : width - seen.filter(Boolean).length
      out.continue = !site.root.length && (room || !width || !blind && seen.every(id => id &&
        !cardHints[id]?.accessEffect && cards[id].type !== 'agenda' && (archives || cards[id].trash == null)))
      const end = endDamage(a, via)
      // Unresolved steals cannot supply certain winning points, but
      // can enable a response. This also applies to unordered samples.
      const points = (prize: number, uncertain = false) =>
        priorSteal || uncertain ? runner.goal - 1 : runner.points + prize
      const upgrades = upgradeDamage(a, site, b.clicks), hazards = archives ? archivesDamage(x) : 0
      let grip = b.hand
      if (room) for (const f of site.root) {
        if (f.id && cards[f.id].type === 'asset') grip -= accessDamage(a, f.id, f, s.id)
      }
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
          if (!win && left && !survivesReply(a, left.hand, left.credits + left.afterRun, left.clicks, points(take.prize))) return out
          return { ...zero, steal: 1, win, value: win ? 48 : 13 + take.prize }
        }
      }
      // A fully revealed HQ is still unordered. Budget the whole
      // breach even when every card in it is individually affordable.
      const minimum = width > 1 ? b.hand - (width === opening ? buffer : reserve(width)) : grip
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
        const gripFee = stealGrip(t.id, site) + (site.root.some(f => f.id === 'daniela_jorge_inacio') ? 2 : 0)
        const leave = left - upgrades - hazards - end
        left -= gripFee
        if (left < 0) { if (leave < 0) out.fatal += t.p; continue }
        if (!t.wins) {
          const after = afterSteal(a, paid.clicks, paid.cash)
          left -= after.damage + stealDamage(a, t.id) + scoreDamage(a) + upgradeDamage(a, site, after.clicks) + hazards + end
          if (left < 0) {
            // An extra steal cost may be declined. The other cards in
            // the root still have to be accessed either way.
            const optional = gripFee || fee || paid.clicks < b.clicks || cardHints[t.id]?.stealCost
            if (!optional || leave < 0) out.fatal += t.p
            continue
          }
          if (!(t.deny && forecast.wins >= 0.5) &&
              !survivesReply(a, Math.min(left, minimum), after.cash + b.afterRun, after.clicks,
                points(stealValue(t.id, archives), multiple))) continue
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
        out.value += w * t.value / t.p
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
      if (out.safe && trash.length) {
        const left = Math.min(minimum, grip - upgrades - hazards - end) - installedTrashDamage(a)
        if (left >= 0) for (const { f, cost, value } of trash) {
          const cash = b.credits - Math.max(0, cost - b.runCredits - trashCredits(a.v, f))
          if (cash >= 0 && survivesReply(a, left, cash + b.afterRun, b.clicks, points(0)))
            out.value = Math.max(out.value, value - 0.6 * cost)
        }
      }
      if (out.safe && !out.continue && out.win < 1 && !room && !archives &&
          !site.root.length && width === 1 && s === entry && (!blind || available.length)) {
        carryCards ??= [...seen.filter((id): id is string => !!id),
          ...(blind ? available.map(t => t.id) : [])]
        out.through = afterSingle(a, site, b, fee, carryCards)
      }
      return out
    },
  }
}

// Decline optional trash. Bound all resources independently, including
// any paid non-winning steal. No guessed points, draws or future reveals.
// Unpriced reactions, forced trashes and per-turn steal locks stop here.
function afterSingle(a: Context, site: Server, b: StealBudget, fee: number, ids: string[]) {
  const v = a.v, r = v.runner, c = v.corp
  const active = [r.identity, c.identity, ...c.scored, ...c.other, ...r.other,
    ...v.rig.filter(f => !f.facedown), ...a.roots,
    ...v.servers.flatMap(s => s.ice.filter(f => f.rezzed))]
    .filter(f => !f.suppressed)
  if (active.some(f => cardHints[f.id!]?.accessListener)) return
  const changes = limitedSteals(a, site) || active.some(f => cardHints[f.id!]?.stealListener)
  const left = { ...b }
  for (const id of ids) {
    const h = cardHints[id]
    const damage = accessDamage(a, id, undefined, site.id)
    // Ambushes can also tag the Runner or trash cards from the stack.
    // A damage estimate alone does not price those changes to a later run.
    if (h?.accessEffect && (!h.accessDamage || damage && (h.accessDamage.core || cards[id].type !== 'agenda'))) return
    const hand = b.hand - damage
    left.hand = Math.min(left.hand, hand)
    if (cards[id].type !== 'agenda') continue
    if (h?.denyCentralSteal !== undefined || h?.psiToStealUninstalled) return
    if (r.points + stealValue(id) >= r.goal) continue
    if (changes || h?.stealEffect || h?.stealCost?.trashProgram) return
    const paid = paySteal(a, { ...b, hand }, id, fee, site)
    if (!paid) continue
    left.hand = Math.min(left.hand, hand - stealGrip(id, site))
    left.clicks = Math.min(left.clicks, paid.clicks)
    left.credits = Math.min(left.credits, paid.cash)
    left.runCredits = Math.min(left.runCredits, Math.max(0, b.runCredits - fee - (h?.stealCost?.credits ?? 0)))
  }
  return left.hand >= 0 ? left : undefined
}

// A previously identified defense can rez before the Runner accesses.
// Leave its identity concealed in the actual seat and all future beliefs.
function readyUpgrades(s: Server, a: Context): Server {
  const live = (f: Face) => {
    const id = f.id ?? f.seenId
    return id && !f.rezzed && !f.suppressed && cards[id]?.type === 'upgrade' &&
      ((cards[id].cost ?? 0) <= a.v.corp.credits || a.server(s.id)?.root.some(g => g.uid === f.uid && g.rezzed))
  }
  return s.root.some(live) ? { ...s, root: s.root.map(f => live(f) ? { ...f, rezzed: true } : f) } : s
}

const stealLocks = new Set(['red_herrings', 'strongbox', 'old_hollywood_grid', 'ben_musashi'])
function blocked(a: Context, site: Server, id: string) {
  const h = cardHints[id]
  if (!remote(site) && (h?.psiToStealUninstalled && a.v.corp.credits > 0 ||
      h?.denyCentralSteal !== undefined && h.denyCentralSteal <= a.v.corp.credits)) return true
  return site.root.some(f => f.rezzed && !f.suppressed && baseDesign(f.id!) === 'old_hollywood_grid') &&
    !a.v.runner.scored.some(f => f.id === id)
}
