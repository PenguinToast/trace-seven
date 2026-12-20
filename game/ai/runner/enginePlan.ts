import { cardHints } from '../../registry.ts'
import { baseDesign } from '../../reboot.ts'
import { cards } from '../../catalog.ts'
import { classes } from '../encounters.ts'
import { breakerValue } from './cards.ts'
import { incomePrograms, persistent } from './payout.ts'
import { programFits, programPrice } from './programs.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, designCount, has, hasDesign, plan, type Plan, skip, spec, visitRig } from '../shared.ts'
import { remainingDeck } from '../remaining.ts'
import { grinderAction } from './grinder.ts'
import { run } from './runs.ts'
import { lethalTagOperation } from './targets.ts'

const mill = 'Use sabotage to put more cards in Archives.'
const setup = 'Prefer useful tools and breakers for the ice already on the table.'

// Connections on the Apartment are still installed. Cards on a
// Peddler are candidates, not an active defense against trashing.
const inventories = new WeakMap<Context, Face[]>()
function inventory(x: Context) {
  let rig = inventories.get(x)
  if (!rig) {
    const cards: Face[] = []
    visitRig(x.v, t => { if (t.id && !t.suppressed && !t.facedown) cards.push(t) })
    inventories.set(x, rig = cards)
  }
  return rig
}

const leak = 'data_leak_reversal'
function denial(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, r = v.runner, c = v.corp, rig = inventory(x)
  const id = baseDesign(f?.id ?? ''), source = baseDesign(v.focus?.id ?? '')
  const installed = (key: string) => hasDesign(rig, key)
  const live = installed(leak), tagged = !!r.tags || installed('paparazzi')
  const protectedRig = installed('fall_guy') || rig.some(t => cardHints[t.id!]?.resourceTrashTax)
  const charge = installed('paparazzi') || rig.some(t => cardHints[t.id!]?.extraClickForEndTag)
  if (a.kind === 'mulligan' || a.kind === 'keep') {
    const keep = r.hand.some(t => baseDesign(t.id!) === leak || t.id === 'inject' || t.id === 'street_peddler')
    return plan(keep === (a.kind === 'keep') ? 8 : 0, setup)
  }
  if (a.pickPurpose === 'host' && id === 'off_campus_apartment' && r.deck)
    return plan(10, setup)
  if (source === 'fall_guy' && a.kind === 'select' && f && rig.includes(f)) {
    const vital = [leak, 'paparazzi', 'joshua_b', 'wireless_net_pavilion', 'hades_shard'].includes(id!) || f.hosted?.length
    return vital ? plan(12, setup) : skip
  }
  if (cardHints[v.focus?.id ?? '']?.extraClickForEndTag && a.answer !== undefined && v.active === 'runner') {
    const take = tagged || ((live || protectedRig) &&
      !lethalTagOperation(x, r.hand.length, c.credits + 2))
    return plan(take === a.answer ? 10 : 0, setup)
  }
  // Damage selection and Faust discards use the same grip. Preserve
  // a backup if the Corp can attack the first copy next turn.
  if (f && r.hand.includes(f) && (a.kind === 'discard' || a.pickPurpose === 'trash')) {
    if (id === leak || id === 'fall_guy' || id === 'paparazzi' && !charge)
      return plan(r.hand.filter(t => t.id === id).length > 1 ? 15 : 1, setup)
  }
  if (v.run || a.replaces?.length) return
  if (a.kind === 'play' && baseDesign(id ?? '') === 'fisk_investment_seminar')
    return plan(c.deck <= 3 ? 48 : (live || r.hand.length <= r.handSize) ? 15.3 : 4, mill)
  if (a.kind === 'ability' && id === leak && c.deck) {
    if (c.deck <= r.clicks) return plan(46, mill)
    if (!lethalTagOperation(x, r.hand.length, c.credits + 2, r.tags))
      return plan(12.4, mill)
  }
  const value = (key: string) => {
    switch (key) {
      case 'fall_guy': return 14
      case 'wireless_net_pavilion': return installed(key) ? -1 : 14
      case 'off_campus_apartment':
        return installed(key) ? -1 : r.hand.some(t => spec(t)?.subtypes.includes('connection')) ? 14.2 : 4
      case leak: return live ? -1 : 15
      case 'paparazzi': return installed(key) ? -1 : live || tagged ? 13 : -1
      case 'joshua_b': return installed(key) ? -1 : 13
      case 'drug_dealer': return installed(key) || r.deck <= 2 ? -1 : 9.3
      case 'street_peddler': return r.deck ? 9.6 : -1
    }
  }
  if (id && (a.kind === 'play' || source === 'street_peddler' && a.kind === 'select' && (!a.pickPurpose || a.pickPurpose === 'install'))) {
    const score = value(id)
    if (score !== undefined) return plan(score, setup)
    if (id === 'inject' && r.deck >= 3 && !(live && tagged)) return plan(11, setup)
  }
  const central = ['archives', 'hq', 'rd']
  const reached = central.some(key => x.m.reached?.[key])
  if (a.kind === 'ability' && id === 'street_peddler' && f) {
    const good = f.hosted?.find(t => t.id && (value(t.id) ?? 0) >= 9 && (t.id !== leak || reached))
    if (good) return plan(14, setup)
    if (!live && has(f.hosted ?? [], leak) && !reached) return skip
  }
  const canInstall = !live && (has(r.hand, leak) || rig.some(t => t.id === 'street_peddler' && has(t.hosted ?? [], leak)))
  if (a.kind === 'run' && canInstall && !reached && r.clicks > 1 && central.includes(a.server!)) {
    const site = x.server(a.server)!
    const route = run(x, site)
    if (route.score > 0 && route.score < 12)
      return plan(10 + (site.ice.length ? 0 : 1) + route.score / 12, route.reason)
  }
  if (a.kind === 'draw' && r.deck && r.hand.length <= r.handSize && !(live && tagged) &&
      (live || designCount(v.decklist, leak) > r.discard.filter(t => baseDesign(t.id!) === leak).length))
    return plan(7.2, setup)
}

const income = 'Fund the next install or run with fewer clicks.'
const pawnshop = 'aesops_pawnshop'
const virus = (t: Face) => spec(t)?.subtypes.includes('virus')
const spent = (t: Face) => (t.id === 'cache' || t.id === 'imp') && !counters(t, 'virus') ||
  baseDesign(t.id!) === 'd4v1d' && !counters(t, 'power')

function shop(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, r = v.runner, rig = inventory(x)
  const id = baseDesign(f?.id ?? ''), source = baseDesign(v.focus?.id ?? '')
  const placed = (key: string) => hasDesign(rig, key)
  if (a.kind === 'keep' || a.kind === 'mulligan') {
    const keep = hasDesign(r.hand, pawnshop) || hasDesign(r.hand, 'wyldside') || has(r.hand, 'medium')
    return plan(keep === (a.kind === 'keep') ? 8 : 0, setup)
  }
  // Turn old viruses back into money and a fresh mill. Keep the
  // last charged multiaccess program. A clean copy works after a purge.
  if (id && f && rig.includes(f) && (source === pawnshop || a.pickPurpose === 'trash')) {
    if (spent(f) && !f.hosted?.length) return plan(24, income)
    if (source === pawnshop && virus(f) && !f.hosted?.length) {
      if (has(r.hand, f.id!) || rig.some(t => t !== f && t.id === f.id)) return plan(12, income)
      if (id === 'imp' && (r.credits <= 4 || placed('clone_chip'))) return plan(9, income)
      if (id === 'datasucker' && !counters(f, 'virus') && r.credits <= 2) return plan(7, income)
    }
  }
  if (a.kind === 'run' && a.server === 'archives' && v.corp.discard.filter(t => !t.id).length >= 3) {
    const route = run(x, x.server('archives')!)
    if (route.score >= 3) return { ...route, score: route.score + 3.1 }
  }
  if (v.run || !id || a.replaces?.length) return
  if (a.kind === 'ability' && id === 'clone_chip' && has(r.discard, 'cache') && r.credits &&
      v.active === 'runner') return plan(12, income)
  if (a.kind === 'play' && id === 'deja_vu' && r.discard.filter(virus).length >= 2)
    return plan(8.2, mill)
  const choose = source === 'clone_chip' || source === 'street_peddler' || source === 'deja_vu'
  if (!(a.kind === 'play' || (choose && a.kind === 'select' && !rig.includes(f!)))) return
  if (id === 'cache') return plan(10.8, income)
  if (!placed(id)) {
    switch (id) {
      case 'grimoire': return plan(11, setup)
      case 'wyldside': if (r.deck >= 5) return plan(10, setup); break
      case 'adjusted_chronotype': if (placed('wyldside')) return plan(12, setup); break
      case pawnshop: return plan(9.7, income)
      case 'medium': return plan(10, 'Several accesses in one breach improve your chance of finding an agenda.')
      case 'faust': return plan(8.8, setup)
      case 'clone_chip': if (has(r.discard, 'cache')) return plan(9.5, income); break
    }
  }
  if (source === 'deja_vu' && f && virus(f)) return plan(8, mill)
}

const opus = 'magnum_opus', contacts = 'professional_contacts', smc = 'self_modifying_code'

function rdMultiaccess(x: Context, a: Action, id?: string) {
  if ((a.kind === 'run' && a.server === 'rd' && has(inventory(x), 'r_d_interface') ||
      a.kind === 'play' && id === 'the_makers_eye') && !x.m.reached?.rd) {
    const route = run(x, x.server('rd')!, a.kind === 'play' ? id : '')
    if (route.score >= 2.5) return { ...route, score: route.score + 4.2 }
  }
}

const kit = 'rielle_kit_peddler_transhuman'
function decoderPlan(x: Context, a: Action, f?: Face) {
  const { v } = x, r = v.runner
  const funding = v.funding
  if (funding && a.kind === 'choice' && !funding.warning && typeof a.mode === 'number') {
    const source = funding.sources.find(t => t.assigned == null)
    if (source?.uid && source.recurring && x.face(source.uid)?.id === 'lockpick' && v.run?.position === 1)
      return plan(10 + a.mode, income)
  }
  if (v.run || a.replaces?.length) return
  const id = f?.id, rig = inventory(x)
  const stealth = rig.filter(t => ['lockpick', 'cloak', 'ghost_runner'].includes(t.id!)).length
  if (a.kind === 'mulligan' || a.kind === 'keep') {
    const keep = r.hand.some(t => ['magnum_opus', 'professional_contacts', 'self_modifying_code'].includes(t.id!))
    return plan(keep === (a.kind === 'keep') ? 8 : 0, setup)
  }
  if (!has(rig, opus) && !has(rig, contacts) && r.deck >= 8) {
    if (a.kind === 'credit' && has(r.hand, contacts) && r.credits < 5) return plan(8, income)
    if (a.kind === 'play' && id === contacts) return plan(11, income)
    if (a.kind === 'draw' && !has(r.hand, contacts) && !has(r.hand, opus) &&
        r.hand.length < r.handSize) return plan(7.5, setup)
  }
  if (a.kind === 'play') {
    if (id === 'refractor' && !has(rig, id)) return plan(10, setup)
    if (['lockpick', 'cloak', 'ghost_runner'].includes(id!) && stealth < 2)
      return plan(stealth ? 7.1 : 9.7, setup)
    if (id === 'magnum_opus' && !has(rig, id) && !has(rig, 'professional_contacts')) return plan(9.2, income)
    if (id === 'r_d_interface') return plan(9.1, 'Several accesses in one breach improve your chance of finding an agenda.')
  }
  if (a.kind === 'ability' && id === 'professional_contacts' && r.deck &&
      (r.hand.length < r.handSize || r.hand.length === r.handSize && r.clicks >= 2))
    return plan(r.credits < 5 ? 9.4 : 7.5, income)
  return rdMultiaccess(x, a, id)
}

const test = 'test_run', scavenge = 'scavenge'

// Scavenge installs a fresh copy of the program, so Test Run's
// delayed return no longer applies. Look for an expensive target
// when the pair is live, or a gap we can exploit immediately.
type Search = { values: Map<string, number>; heap: number; stack: number }
const searches = new WeakMap<Context, Search>()
function testTargets(x: Context) {
  const previous = searches.get(x)
  if (previous) return previous
  const { v } = x, r = v.runner, rig = inventory(x), values = new Map<string, number>()
  const pair = has(r.hand, scavenge)
  const remaining = remainingDeck(v) ?? v.decklist ?? {}
  let heap = 0, stack = 0
  for (const id of Object.keys(v.decklist ?? {})) {
    if (cards[id]?.type !== 'program' || has(rig, id)) continue
    let value = 0
    if (id === opus && !has(rig, contacts)) value = 13
    else if (id === 'femme_fatale' && v.servers.some(s => s.ice.length)) value = pair ? 12 : 7
    else if (id === 'torch' && r.identity.id === kit) value = pair ? 14 : 8
    else if (classes[id]) {
      value = breakerValue(x, id)
      if (value > 0 && pair) value += Math.min(5, (cards[id].cost ?? 0) * 0.7)
    }
    if (!programFits(v, id)) value -= 3
    values.set(id, value)
    if (has(r.discard, id)) heap = Math.max(heap, value)
    if (r.deck && remaining[id]) stack = Math.max(stack, value)
  }
  const targets = { values, heap, stack }
  searches.set(x, targets)
  return targets
}

function tutorPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v, m } = x, r = v.runner
  if (v.run || a.replaces?.length) return
  const rig = inventory(x), id = f?.id, source = baseDesign(v.focus?.id ?? ''), design = baseDesign(id ?? '')
  const hasEngine = has(rig, opus) || has(rig, contacts)
  if (a.kind === 'mulligan' || a.kind === 'keep') {
    const keep = has(r.hand, opus) || has(r.hand, contacts) ||
      v.decklist?.[opus] && (hasDesign(r.hand, test) || has(r.hand, smc)) ||
      hasDesign(r.hand, test) && has(r.hand, scavenge)
    if (keep || v.decklist?.[opus] || v.decklist?.[contacts])
      return plan(!!keep === (a.kind === 'keep') ? 8 : 0, setup)
  }
  if (source === test && a.kind === 'choice' && !v.funding && v.actions.length === 2) {
    // The two sources are offered in Stack, Heap order.
    const { heap, stack } = testTargets(x)
    return plan(v.actions[heap >= stack && heap > 0 ? 1 : 0] === a ? 10 : 0, setup)
  }
  if (source === test && a.pickPurpose === 'install' && id)
    return plan(4 + (testTargets(x).values.get(id) ?? -8), setup)
  if (source === scavenge && m.testProgram && f?.uid === m.testProgram &&
      (a.pickPurpose === 'trash' || a.pickPurpose === 'install')) return plan(25, setup)
  if (a.pickPurpose === 'trash' && f && rig.includes(f)) {
    if (spent(f)) return plan(24, setup)
    if (id === opus) return plan(-14, income)
  }
  if (a.kind === 'play' && id === scavenge) {
    if (rig.some(t => t.uid === m.testProgram)) return plan(18, setup)
    if (rig.some(spent)) return plan(6, setup)
    return skip
  }
  if (a.kind === 'play' && design === test) {
    if (r.clicks < 2 || m.testProgram) return skip
    const { heap, stack } = testTargets(x)
    const target = Math.max(heap, stack)
    if (target >= 6 && has(r.hand, scavenge)) return plan(12, setup)
    // Until turn end, Opus converts the remaining clicks into cash.
    // Draw the returned copy next turn to keep the income stream.
    if (!hasEngine && target >= 10 && r.clicks >= 3) return plan(10, income)
    return target >= 7 && r.credits >= 7 ? plan(5, setup) : skip
  }
  if ((a.kind === 'discard' || a.pickPurpose === 'discard') && (design === test || design === scavenge) &&
      r.hand.filter(t => t.id === id).length === 1 && hasDesign(r.hand, design === test ? scavenge : test))
    return plan(-5, setup)
  if (!hasEngine) {
    if ((a.kind === 'play' || a.pickPurpose === 'install') && (id === opus || id === contacts))
      return plan(12, income)
    if (a.kind === 'play' && id === 'modded' && has(r.hand, opus)) return plan(13, income)
    if (a.kind === 'credit' && r.credits < 5 && (has(r.hand, contacts) || has(r.hand, opus)))
      return plan(9, income)
    if (a.kind === 'draw' && r.deck && r.hand.length < r.handSize &&
        (v.decklist?.[opus] || v.decklist?.[contacts])) return plan(7.3, setup)
  }
  if (a.kind === 'play' && id && has(rig, id) && ['same_old_thing', 'clone_chip', smc].includes(id))
    return plan(-1, setup)
  if (id === contacts && a.kind === 'ability' && r.deck > 0 && r.hand.length <= r.handSize)
    return plan(r.credits < 7 ? 9.3 : 7.1, income)
  if (a.kind === 'play' && id && classes[id] && programFits(v, id) && !has(rig, id)) {
    const value = breakerValue(x, id)
    if (value >= 7) return plan(9.1, setup)
  }
  if (id === 'r_d_interface' && a.kind === 'play') return plan(8.9, setup)
  return rdMultiaccess(x, a, id)
}

const workshop = 'personal_workshop'

// When an encounter is about to replace Nasir's credit pool, convert
// those credits into progress on an installation before the reset.
function nasir(x: Context, a: Action, f?: Face): Plan | undefined {
  if (f?.id !== workshop || a.kind !== 'ability' || a.abilityMode !== 'remove-power') return
  const { v, m } = x
  const ice = x.face(v.run?.ice)
  if (v.runner.credits && !v.runner.identity.suppressed && v.run?.phase === 'approach-ice' &&
      ice?.rezzed && m.nasirIce === ice.uid) return plan(20, income)
}

const overmind = 'overmind', feedback = 'e3_feedback_implants'

// Reinstall Overmind with Scavenge to reload it from the unused memory.
function counterRig(x: Context, a: Action, f?: Face): Plan | undefined {
  const source = baseDesign(x.v.focus?.id ?? '')
  if (baseDesign(f?.id ?? '') !== scavenge && source !== scavenge && source !== feedback) return
  const { v } = x, r = v.runner, rig = inventory(x), id = baseDesign(f?.id ?? '')
  const copy = rig.find(t => baseDesign(t.id!) === overmind)
  const power = counters(copy, 'power')
  if (v.run) {
    if (source === feedback && a.answer && copy && power <= 2)
      return plan(14, 'Stop the dangerous subroutines using the available counters or credits.')
    return
  }
  if (x.m.testProgram) return // Keep the temporary install before recycling a spent backup.
  const free = (r.maxMemory ?? 4) - (r.memory ?? 0)
  if (source === scavenge && a.kind === 'select' && id === overmind) {
    if (a.pickPurpose === 'trash' && !counters(f, 'power')) return plan(25, setup)
    if (a.pickPurpose === 'install' && !power && free >= 2) return plan(20, setup)
  }
  if (a.kind === 'play' && id === scavenge && copy && !power && free >= 2 && !a.replaces?.length)
    return plan(12, setup)
}

// Programs that earn multiple credits indefinitely can pay for a
// whole breaker suite. A self-trashing tutor also frees its memory.
function persistentIncome(x: Context, a: Action, f?: Face) {
  const { v } = x, r = v.runner, id = f?.id ?? a.id
  if (v.run || v.active !== 'runner' || a.replaces?.length || !incomePrograms.some(t => v.decklist?.[t])) return
  const engine = !!id && incomePrograms.includes(id)
  if (engine && a.kind === 'ability' && r.credits < 8 &&
      (!cardHints[id]?.economyAction?.mode || cardHints[id]?.economyAction?.mode === a.abilityMode))
    return plan(9.3, income)
  const rig = inventory(x)
  if (v.corp.points + 2 >= v.corp.goal || persistent.some(t => has(rig, t))) return
  const search = cardHints[v.focus?.id!]?.stackSearchCost !== undefined
  if (engine && (a.kind === 'play' || search && a.kind === 'select' && a.pickPurpose === 'install'))
    return plan(a.kind === 'play' ? 12 : 18, income)
  if (a.kind !== 'credit' && cardHints[id!]?.stackSearchCost === undefined) return
  for (const target of incomePrograms) {
    if (!v.decklist?.[target]) continue
    const cost = programPrice(v, target)
    if (has(r.hand, target)) {
      if (a.kind === 'credit' && r.credits < cost && programFits(v, target)) return plan(8, income)
      continue
    }
    if (!remainingDeck(v)?.[target]) continue
    for (const tutor of [...rig, ...r.hand]) {
      const fee = cardHints[tutor.id!]?.stackSearchCost
      if (fee === undefined) continue
      const installed = rig.includes(tutor)
      const free = (r.maxMemory ?? 4) - (r.memory ?? 0) + (installed ? spec(tutor).memory ?? 0 : 0)
      if (free < (cards[target].memory ?? 0) || !installed && !programFits(v, tutor.id!)) continue
      const price = cost + fee
      if (a.kind === 'credit' && r.credits < price) return plan(8, income)
      if (a.card === tutor.uid && (a.kind === 'play' && !installed ||
          a.kind === 'ability' && installed && r.credits >= price)) return plan(10, income)
    }
  }
}

export function enginePlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const list = x.v.decklist
  const tutor = !!list?.scavenge && designCount(list, test)
  const strategy = designCount(list, leak) && (list?.paparazzi || list?.joshua_b) ? denial :
    cardHints[x.v.runner.identity.id!]?.millVirusInstall && designCount(list, pawnshop) ? shop :
    x.v.runner.identity.id === kit && list?.refractor ? decoderPlan :
    tutor ? tutorPlan : undefined
  const rigPlan = cardHints[x.v.runner.identity.id!]?.replacePoolOnRez && f?.id === workshop ? nasir :
    designCount(list, overmind) && (designCount(list, scavenge) || designCount(list, feedback)) ? counterRig : undefined
  const money = persistentIncome(x, a, f)
  if (!strategy && !rigPlan && !money) return
  if (strategy && x.v.run && a.access === 'trash' && (a.creditCost ?? 0) >= 3 &&
      x.v.runner.credits - (a.creditCost ?? 0) < 6 &&
      !x.roots.some(t => t.uid === x.v.focus?.uid)) return plan(-1, 'Keep cash for the next steal or Sure Gamble.')
  const tactic = money ?? rigPlan?.(x, a, f) ?? strategy?.(x, a, f) ??
    (tutor && strategy === decoderPlan ? tutorPlan(x, a, f) : undefined)
  if (tactic && (a.kind === 'draw' || a.kind === 'play')) {
    const survive = grinderAction(x, a, f?.id ?? '')
    if (survive && (survive.score < 0 || survive.score > tactic.score)) return survive
  }
  return tactic
}
