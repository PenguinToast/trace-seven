import { accessDamage, installedTrashDamage, responseRisk, stealDamage, trashPoints } from './targets.ts'
import { accessWidth } from './closing.ts'
import { remainingFee } from './prizes.ts'
import { baseDesign } from '../../reboot.ts'
import { flatlineBlocked, costlySteal, emptyAgendaHost, stealGrip } from '../historicalDamage.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, plan, remote, spec } from '../shared.ts'

const recycle = 'Recycle the heap before running out of cards.'
const buffer = 'Refill your grip to survive damage on the Corp turn.'
const pe = 'jinteki_personal_evolution'
export const resetStack = (id: string) => !!cardHints[id]?.resetStack
export const heapLocked = (x: Context) => x.roots.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.locksHeap)

const recurringNet = Object.keys(cardHints).filter(id => cardHints[id]?.turnStartNetIfOpen || cardHints[id]?.netOnCorpTrash)
const hazardous = Object.keys(cardHints).filter(id => {
  const h = cardHints[id]!
  return h.accessDamage && !h.accessDamage.installedOnly || h.stealDamage || h.stealDamageCost
})

// Budget mandatory access hits separately from voluntary steal costs.
// Estimate the density of damaging cards from unlocated copies, including
// slots in facedown Archives and remotes. Never treat the lists as ordered.
function blindBreach(x: Context, mill: number) {
  const { opponent, v } = x, c = v.corp
  const canHost = emptyAgendaHost(v)
  let access = 0, fee = 0, gripFee = 0, loss = 0, costly = false
  if (opponent?.list) for (const id of hazardous) {
    const copies = opponent.possible(id)
    if (!copies) continue
    const rule = cardHints[id]!, agenda = cards[id].type === 'agenda'
    const hit = accessDamage(x, id)
    const steal = agenda && !canHost ? stealDamage(x, id) + Number(baseDesign(c.identity.id!) === pe && !c.identity.suppressed) : 0
    access = Math.max(access, hit + steal)
    // Damage paid only to take points doesn't make the misses costly.
    loss += copies * hit
    if (agenda && !canHost) {
      costly ||= !!steal || costlySteal(id)
      gripFee = Math.max(gripFee, rule.stealDamageCost ?? 0)
      fee = Math.max(fee, rule.stealCost?.credits ?? 0)
    }
  }
  let taxing = mill > 0
  if (!taxing && loss > 0) {
    const slots = c.deck + c.hand.length + c.discard.filter(f => !f.id).length +
      v.servers.filter(s => remote(s) && s.root.some(f => !f.id)).length
    taxing = loss / Math.max(1, slots) >= 0.3
  }
  return { access, fee, gripFee, costly, taxing }
}

function readPressure(x: Context) {
  const { v, opponent } = x, c = v.corp, list = opponent?.list
  let startDamage = 0, ronin = 0, trashDamage = 0, drawLimit = Infinity
  for (const site of v.servers) for (const f of site.root) {
    if (f.suppressed) continue
    const effect = cardHints[f.id!]
    if (f.rezzed) {
      trashDamage += effect?.netOnCorpTrash ?? 0
      drawLimit = Math.min(drawLimit, effect?.runnerDrawCap ?? Infinity)
    }
    if (!site.ice.length) startDamage += effect?.turnStartNetIfOpen ?? 0
    if (f.id === 'ronin' && counters(f) >= 4) ronin++
  }
  const id = baseDesign(c.identity.id!)
  if (!c.identity.suppressed && !c.identity.face) startDamage += cardHints[id]?.coreThenProtect ?? 0
  const mill = c.identity.suppressed ? 0 : cardHints[c.identity.id!]?.millOnNetDamage ?? 0
  const blind = blindBreach(x, mill)
  const prison = blind.taxing || !!blind.gripFee || id === pe || !!cardHints[c.identity.id!]?.trashPerFacedown ||
    !!(recurringNet.some(id => list?.[id]) || list?.neural_emp && list?.house_of_knives || trashDamage || startDamage || ronin)
  // Neural EMP needs a run, not a successful breach. Assume one copy
  // in unknown HQ, more only if the seat has seen the actual cards.
  const emp = list?.neural_emp && opponent?.possible('neural_emp') && c.hand.length ?
    Math.max(1, opponent.held?.filter(id => id === 'neural_emp').length ?? 0) : 0
  const knives = c.scored.filter(t => t.id === 'house_of_knives' && !t.suppressed && counters(t, 'agenda')).length
  const personal = id === pe
  // A public turn and draw count is sufficient. If the turn began
  // before the observation window, the resulting cap is an upper bound.
  if (Number.isFinite(drawLimit)) {
    for (let i = (v.events?.length ?? 0) - 1; i >= 0 && drawLimit; i--) {
      const e = v.events![i]
      if (e.kind === 'turn') break
      if (e.kind === 'draw' && e.side === 'runner') drawLimit = Math.max(0, drawLimit - e.count)
    }
  }
  drawLimit = Math.max(0, drawLimit - (x.projectedDraws ?? 0))
  return { prison, knives, personal, ...blind, drawLimit, trashDamage, startDamage, ronin, emp, mill }
}

const memo = new WeakMap<Context, ReturnType<typeof readPressure>>()
function pressure(x: Context) {
  let p = memo.get(x)
  if (!p) memo.set(x, p = readPressure(x))
  return p
}

export const availableDraws = (x: Context) => pressure(x).drawLimit

// Reserve the last copy for the next shuffle. Recursion from the heap
// and playing from grip have different click prices, but the same payoff.
export function resetPriority(x: Context) {
  const r = x.v.runner, p = pressure(x)
  return r.discard.length >= 9 && r.deck <= (p.prison ? 8 : 4) &&
    p.drawLimit >= Math.max(1, Math.min(5, r.hand.length)) && !heapLocked(x) ? 16 : 0
}

function retaliation(x: Context, ran: boolean) {
  const { startDamage, ronin, emp, personal } = pressure(x)
  // Personal Evolution returns when scoring removes Employee Strike.
  return startDamage + 3 * Math.min(3, ronin) + Math.max(Number(personal),
    ran ? Math.min(emp, Math.max(0, 3 - ronin)) : 0)
}

export function grinderAction(x: Context, a: Action, id: string) {
  if (!x.skirmish || x.easy || x.v.phase !== 'action') return
  const { v } = x, r = v.runner, h = r.hand.length, p = pressure(x)
  const reset = resetPriority(x)
  if (a.kind === 'play' && resetStack(id)) {
    if (heapLocked(x) || p.drawLimit < Math.max(1, Math.min(h, cardHints[id]!.resetStack!.draw))) return plan(-5, buffer)
    if (reset) return plan(reset, recycle)
  }
  if (reset && a.kind === 'credit') {
    // Bank for a future reset if the action search cannot fund one now.
    const target = r.hand.find(f => resetStack(f.id!)) ??
      (v.rig.some(f => !f.facedown && !f.suppressed && cardHints[f.id!]?.heapEvent) && r.discard.find(f => resetStack(f.id!)))
    if (target && r.credits < (spec(target).cost ?? 0)) return plan(7, recycle)
  }
  if (!p.prison) return
  const retaliationNeed = retaliation(x, x.m.success || Object.values(x.m.runs ?? {}).some(Boolean))
  const need = Math.min(retaliationNeed, r.handSize)
  const draw = a.kind === 'draw' ? 1 : a.kind === 'play' ? cardHints[id]?.refill?.draw ?? 0 : 0
  if (draw && Math.min(p.drawLimit, r.deck, draw) <= Number(a.kind === 'play') && !cardHints[id]?.refill?.credits)
    return plan(-5, buffer)
  if (r.deck && h < need && draw > Number(a.kind === 'play'))
    return plan(draw >= 2 ? 15 : 13, buffer)
  const ready = Math.min(r.handSize, p.knives + Math.max(3, p.gripFee + 1, p.access + 1))
  if (h < ready && r.deck && draw > Number(a.kind === 'play'))
    return plan(draw >= 2 && p.drawLimit >= 3 ? 10 : 8.5, 'Draw enough cards to survive a breach.')
  if (a.kind === 'credit' && r.credits < p.fee)
    return plan(6.7, 'Keep enough credits to steal an agenda on the next access.')
  if (a.kind === 'play' && !draw && !cards[id].subtypes.includes('run')) {
    const left = r.clicks - (a.clickCost ?? 1)
    const hit = !has(v.rig, 'chrome_parlor') ? cardHints[id]?.selfMeat ?? 0 : 0
    if (need && h - 1 - hit + Math.min(left, r.deck, p.drawLimit) < need) return plan(-5, buffer)
    if (cardHints[id]?.hostInsteadOfSteal && p.costly)
      return plan(24, 'Keep enough cards or credits to survive the Corp’s response to a successful run.')
    if (id === 'employee_strike' && !v.corp.identity.suppressed) return plan(10, 'Use the optional effect this card offers.')
    if (!has(v.rig, id) && (id === 'net_shield' || id === 'feedback_filter' || id === 'caldera'))
      return plan(8.5, 'Prevent net damage during runs.')
    // Preserve cards for damage and steal costs once the stack runs out.
    if (!r.deck && !reset && h <= 4 && cards[id].type !== 'event' &&
        !cards[id].subtypes.includes('icebreaker') && !cardHints[id]?.hostInsteadOfSteal)
      return plan(-2, 'Save this card to absorb damage on the Corp turn.')
  }
  if (a.kind === 'draw' && h >= r.handSize) return plan(-100, 'Save this card to absorb damage on the Corp turn.')
}

export function damageEngine(site: Server, f: Face) {
  if (f.suppressed) return 0
  const effect = cardHints[f.id!]
  if (effect?.turnStartNetIfOpen) return site.ice.length ? 0 : 5
  if (f.id === 'ronin') return counters(f) >= 2 ? 7 : 1
  if (effect?.netOnCorpTrash) return 7
  if (effect?.shuffleArchivesAtStart || effect?.runnerDrawCap !== undefined) return 4
  return 0
}

export function grinderTrash(x: Context, a: Action) {
  if (a.access !== 'trash') return
  const { v } = x, r = v.runner, focus = v.focus, p = pressure(x)
  if (!focus) return
  const effect = cardHints[focus.id!]
  const prize = !focus.suppressed && effect?.pointsOnAccessTrash
    ? plan(25, 'Add an agenda to your score area') : undefined
  const selfHit = !focus.suppressed && effect?.installedTrashNet && x.roots.some(f => f.uid === focus.uid ||
    f.hosted?.some(t => t.uid === focus.uid && t.hostedState === 'installed')) ? effect.installedTrashNet : 0
  const recurring = effect?.turnStartNetIfOpen || effect?.netOnCorpTrash || effect?.shuffleArchivesAtStart
  if (!p.trashDamage && !selfHit) {
    if (prize) return prize
    // Intercept an inactive engine before its first hit. On a central
    // this also avoids a second run and the hit from its own trash.
    const after = a.poolAfter ?? r.credits - (a.creditCost ?? 0)
    if (x.hard && x.skirmish && p.prison && !a.accessSource &&
        recurring && !x.roots.some(f => f.uid === focus.uid) &&
        after >= Math.max(p.fee, remainingFee(x)) && (r.clicks || !responseRisk(x, r.hand.length, after)))
      return plan(8, 'Deny the Corp a useful card and make progress with trash abilities.')
    return
  }
  const site = v.servers.find(s => s.root.some(f => f.uid === focus.uid))
  const hit = selfHit + p.trashDamage + (site ? installedTrashDamage(x) : 0) + (cardHints[a.accessSource ?? '']?.trashWithGrip ?? 0)
  if (prize && r.points + trashPoints(x, focus) >= r.goal) return prize
  // Every copy triggers even on its own trash, including on central
  // accesses. Trashing Bio-Ethics or Ronin can cancel a future hit.
  const stopped = !site ? 0 : effect?.turnStartNetIfOpen && !site.ice.length ? effect.turnStartNetIfOpen :
    focus.id === 'ronin' && counters(focus) >= 4 ? 3 : 0
  const later = Math.max(0, retaliation(x, true) - stopped)
  const freesDraw = effect?.runnerDrawCap !== undefined && !x.roots.some(f =>
    f.uid !== focus.uid && f.rezzed && !f.suppressed && cardHints[f.id!]?.runnerDrawCap !== undefined)
  if (!flatlineBlocked(v) && (hit > r.hand.length || hit + later > r.hand.length + Math.min(r.clicks, r.deck, freesDraw ? Infinity : p.drawLimit)))
    return plan(-50, 'Keep the grip for damage from a steal or the next score.')
  if (prize) return prize
  if (x.hard && !site && !recurring && focus.id !== 'ronin')
    return plan(-2, 'Save the credits for another run.')
}

export function grinderRun(x: Context, site: Server, via: string, grip: number, clicks: number, cash: number, damage: number, canTrash: boolean) {
  if (!x.skirmish || x.easy) return 0
  const p = pressure(x)
  if (!p.prison) return 0
  const { v } = x, r = v.runner
  let bonus = p.mill ? -damage : 0
  let need = retaliation(x, true)
  grip -= p.knives
  if (grip < 0) return -50
  const pile = cardHints[via]?.alternateAccess?.breach ?? site.id
  const central = pile === 'rd' || pile === 'hq'
  const blind = central || site.root.some(t => !t.id)
  if (blind && !cardHints[via]?.skipsCentralAccess) {
    if (grip < p.access && r.deck) return -20
    if (central && p.access && grip === p.access && cardHints[via]?.access?.when === 'source' && r.deck)
      bonus -= 4
    if (cash < p.fee) bonus -= 3
    if (grip < p.gripFee && r.deck) bonus -= 5
    if (grip + Math.min(clicks, r.deck, p.drawLimit) < need + p.access && r.deck) bonus -= 7
    // Once funded and safe, take fresh accesses before building more rig.
    const buffer = Math.max(p.access, p.gripFee)
    const fresh = !x.m.reached?.[site.id]
    if (central && grip >= buffer && fresh) bonus += 2.2
    if (x.hard && central && p.taxing) {
      const size = pile === 'rd' ? v.corp.deck : v.corp.hand.length
      const width = Math.max(1, Math.min(size, accessWidth(x, site, via, {
        hand: grip, clicks, credits: cash, afterRun: 0, runCredits: 0,
      }, true)))
      const known = pile === 'rd' ? x.rd?.slice(0, width) : x.opponent?.held
      const prize = known?.some(id => cards[id]?.type === 'agenda')
      const reserve = width > 1 ? Math.min(2, p.access) : 0
      const ready = grip >= Math.max(buffer, p.gripFee + reserve) && cash >= p.fee
      // Charge for repeated hits on the way in, amortized across all
      // accesses. A known agenda is worth paying that cost.
      const hits = damage + p.knives
      const uncertain = v.corp.credits >= 4 && site.ice.some(f => !f.rezzed)
      if (!prize) {
        bonus -= Math.min(10, 5 * hits * (1 + p.mill) / width)
        if (uncertain && !clicks) bonus -= 7
        if (width > 1 && !ready) bonus -= 5
      }
      // Exploit open routes before the tax comes online. HQ can give
      // a new sample on a repeat run. R&D needs a new top card.
      if (ready && !uncertain && !hits && (clicks || grip >= buffer + need) &&
          (prize || (known?.filter(Boolean).length ?? 0) < (pile === 'rd' ? width : size)))
        bonus += fresh ? 4 : pile === 'hq' && size > 1 ? 5 : 0
    }
  }
  if (remote(site) && site.root.length === 1) {
    const f = site.root[0], payoff = damageEngine(site, f)
    if (payoff && canTrash) {
      const hit = p.trashDamage + installedTrashDamage(x)
      if (grip < hit) return -20
      // These assets don't cause damage on their own. Keep the bank
      // for steals and active damage sources when cash is scarce.
      const effect = cardHints[f.id!]
      const passive = effect?.netOnCorpTrash || effect?.runnerDrawCap !== undefined
      if (!(p.taxing && passive && !p.startDamage && cash < (spec(f).trash ?? 0) + 4)) bonus += payoff
      need += hit
      if (!site.ice.length) need -= effect?.turnStartNetIfOpen ?? 0
      if (f.id === 'ronin' && counters(f) >= 4) need -= 3
    }
  }
  if (site.id === 'archives' && !cardHints[via]?.alternateAccess && !cardHints[via]?.skipsCentralAccess) {
    const shocks = archivesDamage(x)
    if (grip < shocks) return -50
    need += shocks
    if (!v.corp.discard.some(isAgenda)) bonus -= shocks * (p.mill ? 3 : 2)
  }
  if (grip + Math.min(r.deck, clicks, p.drawLimit) < need) bonus -= 16
  return bonus
}

// A non-winning optional steal can leave the grip empty, particularly
// when Genetics Pavilion has already closed the draw action.
export function exposedAfterSteal(x: Context, hand: number, clicks: number) {
  const p = pressure(x)
  if (!x.hard || !p.prison) return false
  const breach = x.v.accessing
  if (breach && (breach.total ?? 0) > breach.index && (breach.from === 'hq' || breach.from === 'rd') &&
      hand < Math.min(2, p.access)) return true
  return hand + Math.min(clicks, x.v.runner.deck, p.drawLimit) < retaliation(x, true)
}

export function extraVirusAccess(x: Context, id: string, amount: number) {
  const p = pressure(x), r = x.v.runner
  if (!x.hard || !p.prison || !p.access) return amount
  const top = x.rd?.[0]
  const cost = id === 'medium' && top && cards[top]?.type === 'agenda' ? stealGrip(top, x.server('rd')) : 0
  if (cost && r.hand.length >= cost && r.hand.length < cost + p.access && !emptyAgendaHost(x.v)) return -amount
  const limit = Math.max(0, r.hand.length - p.access + Number(r.clicks > 0))
  return amount <= limit ? amount : -amount
}

export function archiveHazard(id: string) {
  const h = cardHints[id]
  return h?.damageInArchives ? h.accessDamage?.base ?? 0 : 0
}

export function archivesDamage(x: Context) {
  let removes = 0, damage = 0
  for (const f of x.v.rig) if (!f.facedown && !f.suppressed) removes += cardHints[f.id!]?.removeArchives ?? 0
  for (const t of x.v.corp.discard) {
    const hit = archiveHazard(t.id!)
    if (hit && removes) removes--
    else damage += hit
  }
  return damage
}
