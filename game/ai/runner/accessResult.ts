import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { stealGrip } from '../historicalDamage.ts'
import { hasServerStealTax } from '../serverSteal.ts'
import { counters, stealValue } from '../shared.ts'
import type { Boundary } from './boundary.ts'
import { accessChoice } from './choices.ts'
import { archiveHazard } from './grinder.ts'
import { grip, projectRun, spendRunCredits } from './passage.ts'
import { leaveValue } from './payout.ts'
import {
  accessDamage, afterSteal, localGripFee, paySteal, runnerPointTax, scoreDamage, stealDamage, stealFee,
  trashCredits, trashPoints, trashPool, trashPrice, type StealBudget,
} from './targets.ts'

const active = (f: Face) => !f.suppressed && !f.facedown
const root = (x: Context, f: Face) => x.v.servers.find(s => s.root.some(t => t.uid === f.uid))
const leave: Action = { key: '', kind: 'choice', label: '', access: 'leave' }

// Price the same basic offer as the real access menu, with the balances
// *at* access. The end-of-run reward cannot make either payment.
function offer(x: Context, f: Face, b: StealBudget, from: string, more: number, a: Action) {
  const { v } = x
  const runner = { ...v.runner, credits: b.credits, clicks: b.clicks, hand: grip(v.runner.hand, b.hand, false) }
  return accessChoice({ ...x, v: { ...v, runner, phase: 'access', focus: f, actions: [a, leave],
    accessing: { id: f.id!, from, index: 1, total: more + 1 } } }, a, f.id!)?.score ?? -Infinity
}

export function trashQuote(x: Context, f: Face, b: StealBudget, more = 0, pile?: string) {
  if (!f.id || cards[f.id]?.trash == null) return
  const { v } = x, site = root(x, f), from = site?.id ?? pile ?? v.run?.server ?? ''
  if ((!site && from === 'archives') || v.run?.noAccess || v.run?.noSteal) return
  const h = cardHints[f.id], cost = trashPrice(x, f, site)
  const gripCost = site && f.rezzed && active(f) ? h?.localGripFee ?? 0 : 0
  if (cost && v.run?.noSpend || b.hand < gripCost) return
  const expiring = Math.min(cost, b.runCredits, v.run?.credits ?? b.runCredits)
  const restricted = Math.min(cost - expiring, trashCredits(v, f))
  const temporary = Math.min(cost - restricted, b.runCredits)
  const cash = b.credits - (cost - restricted - temporary)
  if (cash < 0) return
  const forced = site && !f.suppressed && h?.mandatoryAccessTrash ||
    !v.runner.trashableAccess && v.rig.some(t => active(t) && cardHints[t.id!]?.forcedFirstTrash)
  const score = offer(x, f, b, from, more, { ...leave, access: 'trash', creditCost: cost, poolAfter: cash })
  if (!forced && score <= leaveValue) return
  return { value: Math.max(0, score), cost, cash, gripCost, restricted, temporary, forced }
}

function spentLimit(f: Face) {
  return { ...f, turnLimits: [{ label: '', used: true }, ...f.turnLimits?.slice(1) ?? []] }
}

export type AccessOutcome = {
  kind: 'steal' | 'trash' | 'leave'
  /** Updated public zones and balances. closeRun must not pay again. */
  boundary: Boundary
  points: number
  trashValue: number
}

export function accessReactions({ v, roots }: Context) {
  const listeners = [v.corp.identity, v.runner.identity, ...v.rig, ...v.corp.scored, ...v.runner.scored,
    ...v.corp.other.filter(f => f.otherZone === 'resolving'), ...v.runner.other.filter(f => f.otherZone === 'resolving'),
    ...roots.filter(f => f.rezzed), ...v.servers.flatMap(s => s.ice.filter(f => f.rezzed))]
    .filter(active)
  return listeners.map(f => cardHints[f.id!])
}

// Resolve one observed print. The caller owns location probabilities and
// knowledge of the piles. Unpriced reactions stop this branch rather
// than letting a subsequent run depend on its assumed result.
export function accessResult(b: Boundary, card: Face, more = 0,
    reactions = accessReactions(b.x), choice?: 'leave'): AccessOutcome | undefined {
  const { x } = b, { v } = x, id = card.id
  if (b.kind !== 'access' || !id || !cards[id] || v.run?.noAccess) return
  const source = cardHints[b.via], h = cardHints[id]
  const site = x.server(source?.alternateAccess?.breach ?? b.site)!
  const installed = site.root.find(f => f.uid === card.uid)
  const persists = installed?.rezzed && active(installed) && h?.persistentTrash
  const archives = !installed && site.id === 'archives'
  if (!installed && (archives ? !v.corp.discard.some(f => f.uid === card.uid) :
      site.id === 'hq' ? !v.corp.hand.length : site.id !== 'rd' || !v.corp.deck)) return
  if (installed) card = { ...installed, id }
  if (reactions.some(t => t?.accessListener && !t.forcedFirstTrash || archives && t?.archivesListener ||
      t?.alternateTrash || t?.leaveListener) || source?.accessListener || source?.alternateTrash || source?.leaveListener) return
  const budget = { ...b.budget }
  const damage = archives ? archiveHazard(id) : accessDamage(x, id, installed, site.id)
  if (!card.suppressed && h?.accessEffect && (!h.accessDamage || damage && h.accessDamage.cost)) return
  if (damage > budget.hand) return
  if (!damage && cards[id].type !== 'agenda' && cards[id].trash == null)
    return { kind: 'leave', boundary: b, points: 0, trashValue: 0 }
  budget.hand -= damage
  let kind: AccessOutcome['kind'] = 'leave'
  let points = 0, trashValue = 0, restricted = 0, core = 0, returned = 0
  if (cards[id].type === 'agenda') {
    if (h?.denyCentralSteal !== undefined || h?.psiToStealUninstalled) return
    const fee = stealFee(x, counters(card), site)
    const paid = paySteal(x, budget, id, fee, site)
    const local = localGripFee(site)
    const hands = stealGrip(id, site) + local
    const cost = fee + (h?.stealCost?.credits ?? 0)
    if (paid && !(cost && v.run?.noSpend) && !v.run?.noSteal) {
      const optional = hands || cost || budget.clicks > paid.clicks || h?.stealCost?.trashProgram
      const steal = !optional || offer(x, card, budget, site.id, more, { ...leave,
        access: 'steal', creditCost: cost, poolAfter: paid.cash, clickCost: budget.clicks - paid.clicks }) > leaveValue
      if (steal) {
        kind = 'steal'
        points = stealValue(id, archives) - runnerPointTax(x)
        // Don't invent a successor rig after sacrificing a program.
        // At match point there is no successor if the payment is safe.
        if (h?.stealCost?.trashProgram && (v.runner.points + points < v.runner.goal ||
            reactions.some(t => t?.trashListener || t?.trashEffect))) return
        returned = local
        budget.hand -= hands
        budget.credits = paid.cash
        budget.clicks = paid.clicks
        budget.runCredits = Math.max(0, budget.runCredits - cost)
        if (v.runner.points + points < v.runner.goal) {
          const priced = h?.stealDamage || h?.stealDamageCost || h?.stealCost?.clicks || h?.stealCost?.grip
          if (h?.stealEffect && !priced || source?.stealListener ||
              reactions.some(t => t?.stealListener && !t.firstAgendaDamage && !t.eachSteal && !t.stealNet)) return
          const after = afterSteal(x, paid.clicks, paid.cash)
          budget.hand -= after.damage + scoreDamage(x) + stealDamage(x, id)
          budget.credits = after.cash
          budget.clicks = after.clicks
          if (cardHints[v.corp.identity.id!]?.eachSteal) core = after.damage
        }
      }
    }
  } else if (!archives && cards[id].trash != null) {
    if (reactions.some(t => t?.firstRunTrashDiscount)) return
    const trash = trashQuote(x, card, budget, more, site.id)
    if (choice === 'leave' && trash?.forced) return
    if (trash && !choice) {
      if (installed && (card.hosted?.length || persists && more && !hasServerStealTax(id)) ||
          h?.trashEffect && !h.pointsOnAccessTrash && !h.installedTrashNet || source?.trashListener ||
          reactions.some(t => t?.trashListener && !t.netOnCorpTrash && !t.trashRefund)) return
      kind = 'trash'
      points = trashPoints(x, card)
      trashValue = trash.value
      budget.credits = trash.cash
      budget.hand -= trash.gripCost
      returned = trash.gripCost
      budget.runCredits -= trash.temporary
      restricted = trash.restricted
      if (v.runner.points + points < v.runner.goal) {
        budget.hand -= reactions.reduce((n, t) => n + (t?.netOnCorpTrash ?? 0), 0)
        if (installed && !card.suppressed) budget.hand -= h?.installedTrashNet ?? 0
      }
    }
  }
  if (budget.hand < 0) return
  const damaged = budget.hand < b.budget.hand - returned
  if (damaged && (reactions.some(t => t?.beforeDamage || t?.damageListener) ||
      v.runner.hand.some(f => cardHints[f.id!]?.trashEffect))) return
  const paid = spendRunCredits(x, site, b.budget.runCredits - budget.runCredits)
  function payTrash(f: Face) {
    const n = restricted && Math.min(restricted, trashPool(f, card))
    if (n) {
      restricted -= n
      f = { ...f, counters: { ...f.counters, credit: counters(f, 'credit') - n } }
    }
    const refund = active(f) && !f.turnLimits?.[0]?.used && cardHints[f.id!]?.trashRefund
    if (kind !== 'trash' || !refund) return f
    budget.credits += refund
    return spentLimit(f)
  }
  const identity = payTrash(paid.runner.identity)
  const rig = kind === 'trash' ? paid.rig.map(payTrash) : paid.rig
  const moved = { id, uid: card.uid }
  const capacity = points && reactions.reduce((n, t) => n + (t?.capacityPerPoint ?? 0) * points, 0)
  const runner = { ...paid.runner, identity, credits: budget.credits, clicks: budget.clicks,
    deck: Math.max(0, paid.runner.deck - (damage ? h?.millOnAccess ?? 0 : 0)) + returned,
    hand: grip(paid.runner.hand, budget.hand, budget.hand < paid.runner.hand.length),
    handSize: paid.runner.handSize - core + capacity, maxMemory: (paid.runner.maxMemory ?? 0) + capacity,
    points: paid.runner.points + points, trashableAccess: paid.runner.trashableAccess || cards[id].trash != null }
  const corp = { ...paid.corp }
  if (kind === 'steal') {
    const current = corp.other.find(f => f.otherZone === 'resolving' && cards[f.id!]?.subtypes.includes('current'))
    if (current) {
      if (v.runner.identity.suppressed || v.rig.some(f => f.suppressed)) return
      corp.other = corp.other.filter(f => f !== current)
      corp.discard = [...corp.discard, { id: current.id, uid: current.uid }]
    }
  }
  let servers = paid.servers
  if (kind !== 'leave') {
    if (installed) servers = servers.map(s => s.id === site.id ? {
      ...s, root: s.root.filter(f => f.uid !== card.uid),
      ...(kind === 'trash' && persists && { persistentUpgrades: [...s.persistentUpgrades ?? [], id] }),
    } : s)
    else if (archives) corp.discard = corp.discard.filter(f => f.uid !== card.uid)
    else if (site.id === 'rd') corp.deck--
    else if (site.id === 'hq') corp.hand = corp.hand.slice(1)
    if (kind === 'steal' || !card.suppressed && h?.pointsOnAccessTrash) runner.scored = [...runner.scored, moved]
    else corp.discard = [...corp.discard, moved]
  }
  let next = projectRun(x, { ...paid, runner, corp, rig, servers })
  if (kind === 'steal') {
    const taken = site.id === 'archives' && x.turnSetup?.taken !== 'ordinary' ? 'archives' : 'ordinary'
    next.turnSetup = { ...x.turnSetup, taken }
    if (scoreDamage(x)) next = projectRun(next, { ...next.v, servers: servers.map(s => ({ ...s,
      root: s.root.map(f => {
        const hit = cardHints[f.id!]?.firstAgendaDamage
        if (!f.rezzed || f.suppressed || f.turnLimits?.[0]?.used || !hit) return f
        const power = Math.max(0, counters(f, 'power') - hit.maxPower)
        return spentLimit({ ...f, counters: { ...f.counters, power } })
      }) })) })
  }
  return { kind, boundary: { ...b, x: next, budget }, points, trashValue }
}
