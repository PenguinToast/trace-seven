import { installedTrashDamage } from './targets.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, has, isAgenda, plan, remote, spec } from '../shared.ts'

const recycle = 'Recycle the heap before running out of cards.'
const buffer = 'Refill your grip to survive damage on the Corp turn.'
const pu = 'jinteki_potential_unleashed'
const pe = 'jinteki_personal_evolution'
const hostile = 'hostile_infrastructure'
const bio = 'bio_ethics_association'
const museum = 'museum_of_history'
const pavilion = 'genetics_pavilion'
export const resetStack = (id: string) => id === 'levy_ar_lab_access' || id === 'ashen_epilogue'

function readPressure(x: Context) {
  const { v, opponent } = x, c = v.corp, list = opponent?.list
  let ethics = 0, ronin = 0, infrastructure = 0
  for (const site of v.servers) for (const f of site.root) {
    if (f.suppressed) continue
    if (f.rezzed && f.id === hostile) infrastructure++
    if (f.id === bio && !site.ice.length) ethics++
    if (f.id === 'ronin' && counters(f) >= 4) ronin++
  }
  const id = c.identity.id
  const prison = id === pu || id === pe || id === 'industrial_genomics_growing_solutions' ||
    !!(list?.[bio] || list?.[hostile] || list?.neural_emp && list?.house_of_knives || infrastructure || ethics || ronin)
  // Neural EMP needs a run, not a successful breach. Assume one copy
  // in unknown HQ, more only if the seat has seen the actual cards.
  const emp = list?.neural_emp && opponent?.possible('neural_emp') && c.hand.length ?
    Math.max(1, opponent.held?.filter(id => id === 'neural_emp').length ?? 0) : 0
  const knives = c.scored.filter(t => t.id === 'house_of_knives' && !t.suppressed && counters(t, 'agenda')).length
  const personal = id === pe
  // A public turn and draw count is sufficient. If the turn began
  // before the observation window, the resulting cap is an upper bound.
  let drawLimit = Infinity
  if (x.roots.some(f => f.rezzed && !f.suppressed && f.id === pavilion)) {
    drawLimit = 2
    for (let i = (v.events?.length ?? 0) - 1; i >= 0 && drawLimit; i--) {
      const e = v.events![i]
      if (e.kind === 'turn') break
      if (e.kind === 'draw' && e.side === 'runner') drawLimit = Math.max(0, drawLimit - e.count)
    }
  }
  const obokata = !!list?.obokata_protocol && !!opponent?.possible('obokata_protocol') && !has(v.rig, 'film_critic')
  const fetal = !!list?.fetal_ai && !!opponent?.possible('fetal_ai')
  const access = Math.max(list?.snare && c.credits >= 4 && opponent?.possible('snare') ? 3 : 0,
    fetal ? (personal ? 3 : 2) : 0)
  return { prison, knives, personal, obokata, fetal, access, drawLimit, infrastructure, ethics, ronin, emp,
    mill: id === pu && !c.identity.suppressed }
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
  return p.drawLimit > 0 && r.discard.length >= 9 && r.deck <= (p.prison ? 8 : 4) ? 16 : 0
}

function retaliation(x: Context, ran: boolean) {
  const { ethics, ronin, emp, personal } = pressure(x)
  // Personal Evolution returns when scoring removes Employee Strike.
  return ethics + 3 * Math.min(3, ronin) + Math.max(Number(personal),
    ran ? Math.min(emp, Math.max(0, 3 - ronin)) : 0)
}

export function grinderAction(x: Context, a: Action, id: string) {
  if (!x.skirmish || x.easy || x.v.phase !== 'action') return
  const { v } = x, r = v.runner, h = r.hand.length, p = pressure(x)
  const reset = resetPriority(x)
  if (reset) {
    if (a.kind === 'play' && resetStack(id)) return plan(reset, recycle)
    const heap = r.discard.find(f => resetStack(f.id!))
    if (a.kind === 'play' && heap && (id === 'deja_vu' || id === 'same_old_thing' && !has(v.rig, id)))
      return plan(10, recycle)
    const target = r.hand.find(f => resetStack(f.id!)) ?? (has(v.rig, 'same_old_thing') && heap)
    if (a.kind === 'credit' && target && r.credits < (spec(target).cost ?? 0))
      return plan(7, recycle)
  }
  if (!p.prison) return
  if (a.kind === 'play' && resetStack(id) && p.drawLimit === 0) return plan(-5, buffer)
  const retaliationNeed = retaliation(x, x.m.success || Object.values(x.m.runs ?? {}).some(Boolean))
  const need = Math.min(retaliationNeed, r.handSize)
  const draw = a.kind === 'draw' ? 1 : a.kind === 'play' ? cardHints[id]?.refill?.draw ?? 0 : 0
  if (draw && Math.min(p.drawLimit, r.deck, draw) <= Number(a.kind === 'play') && !cardHints[id]?.refill?.credits)
    return plan(-5, buffer)
  if (r.deck && h < need && draw > Number(a.kind === 'play'))
    return plan(draw >= 2 ? 15 : 13, buffer)
  const ready = Math.min(r.handSize, p.knives + Math.max(p.obokata ? 5 : 3, p.access + 1))
  if (h < ready && r.deck && draw > Number(a.kind === 'play'))
    return plan(draw >= 2 && p.drawLimit >= 3 ? 10 : 8.5, 'Draw enough cards to survive a breach.')
  if (a.kind === 'credit' && p.fetal && r.credits < 2 && !has(v.rig, 'film_critic'))
    return plan(6.7, 'Keep enough credits to steal an agenda on the next access.')
  if (a.kind === 'play' && !draw && !cards[id].subtypes.includes('run')) {
    const left = r.clicks - (a.clickCost ?? 1)
    const hit = (id === 'net_ready_eyes' || id === 'titanium_ribs') && !has(v.rig, 'chrome_parlor') ? 2 : 0
    if (need && h - 1 - hit + Math.min(left, r.deck, p.drawLimit) < need) return plan(-5, buffer)
    if (id === 'employee_strike' && !v.corp.identity.suppressed) return plan(10, 'Use the optional effect this card offers.')
    if (!has(v.rig, id) && (id === 'net_shield' || id === 'feedback_filter' || id === 'caldera'))
      return plan(8.5, 'Prevent net damage during runs.')
    // Preserve cards for damage and steal costs once the stack runs out.
    if (!r.deck && !reset && h <= 4 && cards[id].type !== 'event' &&
        !cards[id].subtypes.includes('icebreaker') && id !== 'film_critic')
      return plan(-2, 'Save this card to absorb damage on the Corp turn.')
  }
  if (a.kind === 'draw' && h >= r.handSize) return plan(-100, 'Save this card to absorb damage on the Corp turn.')
}

export function damageEngine(site: Server, f: Face) {
  if (f.suppressed) return 0
  if (f.id === bio) return site.ice.length ? 0 : 5
  if (f.id === 'ronin') return counters(f) >= 2 ? 7 : 1
  if (f.id === hostile) return 7
  if (f.id === museum || f.id === pavilion) return 4
  return 0
}

export function grinderTrash(x: Context, a: Action) {
  if (a.access !== 'trash') return
  const { v } = x, r = v.runner, focus = v.focus, p = pressure(x)
  if (!focus || !p.infrastructure) return
  const site = v.servers.find(s => s.root.some(f => f.uid === focus.uid))
  const hit = p.infrastructure + (site ? installedTrashDamage(x) : 0) + (cardHints[a.accessSource ?? '']?.trashWithGrip ?? 0)
  // Every copy triggers even on its own trash, including on central
  // accesses. Trashing Bio-Ethics or Ronin can cancel a future hit.
  const stopped = !site ? 0 : focus.id === bio && !site.ice.length ? 1 :
    focus.id === 'ronin' && counters(focus) >= 4 ? 3 : 0
  const later = Math.max(0, retaliation(x, true) - stopped)
  if (hit > r.hand.length || hit + later > r.hand.length + Math.min(r.clicks, r.deck, focus.id === pavilion ? Infinity : p.drawLimit))
    return plan(-50, 'Keep the grip for damage from a steal or the next score.')
  if (x.hard && !site && ![hostile, bio, museum, 'ronin'].includes(focus.id!))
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
  const central = site.id === 'rd' || site.id === 'hq'
  const blind = central || site.root.some(t => !t.id)
  if (blind && !cardHints[via]?.skipsCentralAccess) {
    if (grip < p.access && r.deck) return -20
    if (central && p.access && grip === p.access && cardHints[via]?.access?.when === 'source' && r.deck)
      bonus -= 4
    if (p.fetal && cash < 2 && !has(v.rig, 'film_critic')) bonus -= 3
    if (p.obokata && grip < 4 && r.deck) bonus -= 5
    if (grip + Math.min(clicks, r.deck, p.drawLimit) < need + p.access && r.deck) bonus -= 7
    // Once funded and safe, take fresh accesses before building more rig.
    if (central && grip >= Math.max(p.access, p.obokata ? 4 : 0) && !x.m.reached?.[site.id])
      bonus += 2.2
  }
  if (remote(site) && site.root.length === 1) {
    const f = site.root[0], payoff = damageEngine(site, f)
    if (payoff && canTrash) {
      const hit = p.infrastructure + installedTrashDamage(x)
      if (grip < hit) return -20
      bonus += payoff
      need += hit
      if (f.id === bio && !site.ice.length) need--
      if (f.id === 'ronin' && counters(f) >= 4) need -= 3
    }
  }
  if (site.id === 'archives' && !cardHints[via]?.alternateAccess && !cardHints[via]?.skipsCentralAccess) {
    const shocks = v.corp.discard.filter(t => t.id === 'shock' || t.id === 'breached_dome').length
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
  if (id === 'medium' && x.rd?.[0] === 'obokata_protocol' && r.hand.length >= 4 &&
      r.hand.length < 4 + p.access && !has(x.v.rig, 'film_critic')) return -amount
  const limit = Math.max(0, r.hand.length - p.access + Number(r.clicks > 0))
  return amount <= limit ? amount : -amount
}
