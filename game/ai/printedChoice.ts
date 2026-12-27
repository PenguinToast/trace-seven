import { cards } from '../catalog.ts'
import type { CardHints } from '../engine/cardHints.ts'
import { cardHints, advanceable } from '../registry.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { clickToll } from './choiceCosts.ts'
import { purgeTarget, tutor } from './corp/historical.ts'
import { flatlineBlocked, meatBonus, meatShield } from './historicalDamage.ts'
import { classes } from './encounters.ts'
import { gripValue, installedValue } from './runner/choices.ts'
import { run } from './runner/runs.ts'
import { canClear, tagThreat } from './runner/tags.ts'
import { lethalTagOperation } from './runner/targets.ts'
import { corpTraits, engineCards } from './traits.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from './shared.ts'

const protect = 'Keep the single copies that can get through known ice.'
const score = 'Complete your scoring requirement first.'
const defend = 'Stop the Runner before access.'
const search = 'Retrieve the card most useful for your next score.'
const cash = 'Keep your resources for the next window.'

// The Corp makes the partition but cannot choose which half resolves.
// Value the *cheaper* half, accounting for an empty rig and cumulative
// damage. The Runner also chooses which installed program to lose.
function split(x: Context, penalties: NonNullable<CardHints['splitPenalty']>, mask: number) {
  const programs = x.v.rig.filter(f => !f.facedown && spec(f)?.type === 'program')
  const cheapest = programs.length
    ? Math.min(...programs.map(f => installedValue(x, { card: f.uid }, f.id!))) : 0
  function loss(mask: number) {
    let damage = 0, cost = 0
    for (const [j, p] of penalties.entries()) {
      if (!(mask & (1 << j))) continue
      damage += (p.net ?? 0) + (p.core ?? 0)
      cost += (p.clicks ?? 0) + (p.core ?? 0) * 1.6 + (p.program ? 0.55 * cheapest : 0)
    }
    if (damage > x.v.runner.hand.length && !flatlineBlocked(x.v)) return 50
    return cost + Math.min(x.v.runner.hand.length, damage)
  }
  const a = loss(mask)
  if (x.v.side === 'runner') return plan(-a, protect)
  return plan(Math.min(a, loss(mask ^ ((1 << penalties.length) - 1))), defend)
}

function shift(x: Context, a: Action, f: Face | undefined, rule: CardHints['moveAdvance']) {
  if (typeof a.mode === 'number') return plan(a.mode, score)
  if (!f?.id || a.kind !== 'select') return
  const sites = x.v.servers
  function value(t: Face, adding: boolean) {
    const site = sites.find(s => s.ice.includes(t) || s.root.includes(t))
    if (!site) return 0
    if (rule === 'all' && isAgenda(t))
      return left(t) >= Number(adding) && site.id !== x.v.run?.server ? 10 : 0
    if (!advanceable.has(t.id!)) return 0
    if (rule === 'ice' && !site.ice.includes(t)) return 0
    return site.id === x.v.run?.server ? 5 : site.root.some(isAgenda) || !remote(site) ? 2 : 1
  }
  if (!x.v.actions.some(o => o.mode === 'decline')) return plan(value(f, true), score)
  const destinations = sites.flatMap(s => rule === 'ice' ? s.ice : [...s.ice, ...s.root]).filter(t => t.uid !== f.uid)
  const improvement = Math.max(0, ...destinations.map(t => value(t, true))) - value(f, false)
  return improvement > 0 ? plan(improvement, 'Move a spare counter without delaying an agenda.') : skip
}

function pricedSearch(x: Context, a: Action, f?: Face) {
  const { side, runner: r, corp: c } = x.v
  if (side === 'runner' && typeof a.mode === 'number') {
    // The highest offer guarantees refusal. With little cash the
    // maximum possible loss is small even against a very rich Corp.
    const deny = r.credits <= 2 || c.credits <= 1
    const price = deny ? (r.credits <= 2 ? x.v.actions.length - 1 : c.credits + 1) : 2
    return plan(10 - Math.abs(a.mode - price), cash)
  }
  if (side === 'corp' && a.answer) {
    const cost = a.terms?.cost?.args?.[0]
    if (typeof cost === 'number' && (cost >= 3 || cost && c.credits - cost < 2)) return skip
    return c.deck > 1 ? plan(7, search) : skip
  }
  if (side === 'corp' && a.pickByTitle && f?.id) return plan(tutor(x, f), search)
}

export function printedChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, source = v.focus?.id
  if (!source) return
  const h = cardHints[source], r = v.runner
  if (h?.splitPenalty) {
    if (a.splitMask !== undefined) return split(x, h.splitPenalty, a.splitMask)
    if (v.side === 'runner' && f?.id && a.kind === 'select')
      return plan(12 - installedValue(x, a, f.id), protect)
  }
  if (h?.pricedSearch) return pricedSearch(x, a, f)
  if (h?.serverTax?.orClick) {
    // The menu offers the click first, then credit loss. Private
    // choice values aren't projected as modes in this prompt.
    if (v.side === 'runner' && !a.pickPurpose && v.actions.length === 2) {
      const use = clickToll(x, h.serverTax, r.credits, r.clicks)
      return plan(a === v.actions[use.clicks ? 0 : 1] ? 8 : 0, cash)
    }
    if (v.side === 'corp' && a.pickPurpose === 'targetServer' && typeof a.mode === 'string') {
      const s = x.server(a.mode)
      if (s) return plan((s.root.some(isAgenda) ? 8 : s.id === 'rd' ? 6 :
        s.id === 'hq' ? 4 + Math.min(3, v.corp.hand.filter(isAgenda).length) : 1) - s.ice.length, defend)
    }
  }
  if (v.side === 'corp') {
    const first = x.m.searched
    if (h?.pairedSearch && a.kind === 'select' && f?.id && first &&
        first.source === v.focus?.uid && v.pickProgress?.picked[0] === first.uid) {
      const corp = { ...v.corp, hand: [...v.corp.hand, first] }
      return plan(tutor({ ...x, v: { ...v, corp } }, f), search)
    }
    // The second menu focuses the target. Keep the public reaction
    // source so a free award isn't mistaken for a variable payment.
    const grant = cardHints[v.reaction?.source ?? v.accessing?.id ?? '']?.grantCounters
    if (grant && typeof a.mode === 'number' && !a.pickPurpose)
      return plan(a.mode, 'Advance a card that can use the counters.')
    if (h?.grantCounters && a.kind === 'select' && f?.id) {
      if (spec(f).side !== 'corp' || h.grantCounters === 'power' && spec(f).faces.length) return skip
      return plan(isAgenda(f) && left(f) > 0 ? 12 : 3, 'Advance a card that can use the counters.')
    }
    if (h?.moveAdvance) return shift(x, a, f, h.moveAdvance)
    if (h?.denyCentralSteal && a.answer) return plan(12, defend)
    if (h?.revealToCycle && a.answer) return plan(8, cash)
    if (h?.setupModes && a.pickPurpose === 'mode') {
      if (a.mode === 'purge' && v.corp.credits && purgeTarget(x)) return plan(10, defend)
      if (a.mode === 'draw') return v.corp.deck ? plan(8, search) : skip
      if (a.mode === 'arrange') return plan(5, search)
      return plan(0, cash)
    }
    if (h?.returnUnrezzed && a.kind === 'select' && f?.id) {
      const importantIce = v.servers.some(s => s.ice.includes(f) && (s.root.some(isAgenda) || !remote(s)))
      return plan((isAgenda(f) ? 0 : importantIce ? 1 : 5) - counters(f), cash)
    }
    if ((h?.recycleAndStack || h?.recycleToBottom) && a.kind === 'select' && f?.id) {
      // Remove exposed agendas from Archives. Keep a useful non-agenda
      // out of the shuffle to put it on top before the next draw.
      const agenda = isAgenda(f), value = tutor(x, f)
      if (a.pickPurpose === 'recycle') return plan(agenda ? 20 : 15 - value, search)
      return plan(agenda ? (v.pickProgress || h.recycleToBottom ? 20 : -1) : value, search)
    }
    if (h?.trashCategory && !a.pickPurpose && v.actions.length === h.trashCategory.length) {
      const group = h.trashCategory[v.actions.indexOf(a)]
      if (!group) return
      const targets = v.rig.filter(t => !t.facedown && spec(t)?.type === group.type &&
        (!group.subtype || spec(t).subtypes.includes(group.subtype)))
      return plan(targets.reduce((n, t) => n + 2 + (spec(t).cost ?? 0), 0),
        'Remove a tool the Runner would otherwise use every turn.')
    }
    // A pregame asset declaration chooses a new face. A server tax
    // applies even through a complete breaker suite.
    if (a.cardPick && a.id && spec(v.focus)?.type === 'asset' && spec(v.focus).faces?.length) {
      const face = cardHints[a.id]
      return plan(face?.serverTax?.net ? 9 : face?.startIncome ? 5 : 3, defend)
    }
    return
  }
  if (h?.cycleHand && a.pickPurpose === 'trash' && f?.id) {
    const spare = has(v.rig, f.id) || r.hand.some(t => t.uid !== f.uid && t.id === f.id)
    const value = gripValue(x, f.id, spare)
    return spare || r.deck && value < 4 ? plan(10 - value, protect) : skip
  }
  if (h?.scoreMeatOrTags && !a.pickPurpose && v.actions.length === 2) {
    const { meat, tags } = h.scoreMeatOrTags
    const damage = Math.max(0, meat + meatBonus(v) - meatShield(v))
    const lethal = damage > r.hand.length && !flatlineBlocked(v)
    const takeTags = lethal || (damage > tags && !tagThreat(x, (r.tags ?? 0) + tags))
    return plan(a === v.actions[takeTags ? 1 : 0] ? 10 : 0, cash)
  }
  if (h?.trashInstalledForAccess && a.pickPurpose === 'trash' && f?.id) {
    const value = installedValue(x, a, f.id)
    const ample = v.run?.server === 'hq' ? v.corp.hand.length > 1 : v.corp.deck > 1
    const cheap = value <= 1 || f.facedown || (!classes[f.id] && value <= 3 &&
      !f.hosted?.length && !engineCards.has(f.id) && !cardHints[f.id]?.access && (spec(f).cost ?? 0) <= 1)
    return ample && cheap ? plan(8 - value, protect) : skip
  }
  if (h?.bottomAccess && a.answer !== undefined && v.accessing)
    return plan(a.answer !== (cards[v.accessing.id]?.type === 'agenda') ? 8 : 0,
      'Several accesses in one breach improve your chance of finding an agenda.')
  if (h?.nameAccessTrash && a.cardPick && a.id) {
    const id = a.id, target = cards[id], scout = x.opponent
    if (target?.side !== 'corp' || target.type === 'agenda' || target.type === 'identity') return skip
    const live = scout?.list ? scout.possible(id) : scout?.seen[id] ?? 0
    const root = x.roots.filter(t => t.id === id || t.seenId === id).length
    const threat = corpTraits.priorityAssets.has(id) || corpTraits.priorityUpgrades.has(id) ||
      corpTraits.fastAdvance.has(id) || corpTraits.tagPayoff.has(id)
    const staple = target.faction === 'neutral_corp' && target.subtypes.includes('transaction') && cardHints[id]?.refill?.credits
    return plan((live + 1.5 * root) * (threat ? 1.3 : 1) + (staple ? 0.2 : 0),
      'Deny the Corp a useful card and make progress with trash abilities.')
  }
  if (h?.centralSabotage && f?.id && spec(f).type === 'event') {
    const effect = cardHints[f.id]
    // Hosted events play without a click after success. Prefer a
    // guaranteed swing in funds, then more attacks on open centrals.
    if (effect?.refill?.credits)
      return plan(5 + effect.refill.credits + Math.min(v.corp.credits, effect.drainCorp ?? 0), cash)
    const attack = spec(f).subtypes.includes('run') && !effect?.skipsCentralAccess
    if (attack && !a.cardPick) {
      const lane = effect?.runLane
      const options = v.servers.filter(s => !remote(s) && (!lane || lane === 'main' || lane === s.id))
      const next = { ...x, v: { ...v, run: undefined } }
      return plan(Math.max(-1, ...options.map(s => run(next, s, f.id).score)), 'Stay in the run.')
    }
    const createsAttack = effect?.createEvents && cardHints[effect.createEvents.id]?.freeAccessTrash
    return plan((effect?.freeAccessTrash ? 7 : createsAttack ? 6 : attack ? 5 : effect?.createEvents ? 4 : 1) -
      0.2 * (spec(f).cost ?? 0), cash)
  }
  if (h?.centralCycle && a.kind === 'choice' && !a.pickPurpose && v.actions.length === 5) {
    const draw = r.deck && r.hand.length < 2
    return plan(a === v.actions[draw ? 1 : 0] ? 10 : 0, cash)
  }
  if (h?.delayedRunReward && a.pickPurpose === 'targetServer' && typeof a.mode === 'string') {
    const site = x.server(a.mode)
    if (site && remote(site)) return skip // May disappear before the required run.
  }
  if (v.run && (h?.endOrTag || h?.endOrTagCost) && (a.subEffect?.tag || a.mode === 'pay')) {
    const site = x.server(v.run.server)
    const prize = site?.root.some(t => isAgenda(t) && r.points + (spec(t).points ?? 0) >= r.goal)
    const sub = x.face(v.run.ice)?.subs?.[h.endOrTag?.clickSub ?? -1]
    const clicks = r.clicks - Number(!!sub && !sub.broken && !sub.fired)
    const budget = { clicks, credits: r.credits, hand: r.hand.length, runCredits: v.run.credits ?? 0, afterRun: 0 }
    if (!prize && a.subEffect?.tag && !canClear(x, budget) && !flatlineBlocked(v) &&
        lethalTagOperation(x, r.hand.length, v.corp.credits + 2, (r.tags ?? 0) + 1))
      return plan(-10, 'End the run if the cost of continuing is too high.')
    if (!prize && (a.creditCost ?? 0) > (v.run.credits ?? 0) + 3 && site && !remote(site))
      return plan(-10, 'Save the toll for a run that can reach an agenda.')
  }
}
