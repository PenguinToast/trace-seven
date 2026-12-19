import { corpTraits } from '../traits.ts'
import { expendable, fireClearinghouse } from './turnAssets.ts'
import { cards, historicalIds } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceThreat, protection, trap } from './defense.ts'
import { advancedInstallChoice, strandedInstall } from './advancedInstall.ts'
import { historicalChoice, historicalResource } from './historical.ts'
import { corpInstall } from './install.ts'
import { preserveArchives, regenesisChoice } from './regenesis.ts'
import { recyclingPlan } from './recyclePlan.ts'
import { spendsLastTurns, unsafeOperation } from './drawCount.ts'
import { exposesTop, research } from './research.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import { clearOne, counterValue, virusValue } from './purge.ts'
import { costsScore } from './recycling.ts'
import { hqRescue } from './rezAssets.ts'
import { bioroidLock } from './rezIce.ts'
import { movePriority, recallAgenda, serviceCounters, useVoid } from './rezUpgrades.ts'
import { iceEffects, subDanger } from '../encounters.ts'
import { psiFollowUp } from '../psi.ts'
import { defaultServer, findScoringLine, protectedRemotes, recoverable } from './scoring.ts'
import { bioroidCost } from './leo.ts'
import { bonusAction, mirrormorph } from './mirrormorph.ts'
import { acceleration, lethalResponse, lethalTagDamage, psiCover } from './tactics.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'

const damage = 'Take the damage line when it can exhaust the Runner’s grip.'
const funds = 'Preserve the credits that let you score or defend the next run.'
const protect = 'Keep agendas out of vulnerable servers and Archives.'

// The public key follows the printed arrow even when another piece
// gains it. Positions alone lose track of granted or doubled rows.
const copyArrows = new Set(Object.entries({ wormhole: 0, orion: 1, ravana_1_0: 0, upayoga: 1 }).map(([id, index]) => {
  const rows = cards[id].text.split('\n').filter(t => t.startsWith('[subroutine]'))
  return rows[index].slice('[subroutine]'.length).trim()
}))
type Row = NonNullable<Face['subs']>[number]
const copies = (row: Row) => !!row.labelMessage && copyArrows.has(row.labelMessage.key)

function copiedArrow(x: Context, a: Action, f?: Face) {
  const rows = x.v.focus?.subs
  if (!rows?.some(copies) || !x.v.servers.some(s =>
      s.ice.some(t => t.rezzed && (t.id === 'wormhole' || t.id === 'ravana_1_0')))) return
  // Two Wormholes can keep offering each other forever. Prefer an
  // immediate effect on both menus, including Orion's end-the-run.
  const value = (row: Row) => copies(row) ? -10 :
    (row.subEffect?.damage ?? 0) > x.v.runner.hand.length ? 20 : subDanger(row.subEffect)
  const reason = 'Resolve this effect to continue play.'
  if (a.pickPurpose === 'fireSub' && typeof a.mode === 'number' && rows[a.mode])
    return plan(value(rows[a.mode]), reason)
  if (a.kind === 'select' && !a.pickPurpose && f?.rezzed && f.subs?.length &&
      x.v.actions.some(t => x.face(t.card)?.subs?.some(copies))) {
    const best = Math.max(...f.subs.map(value))
    // Even without a plain row, Ravana can leave the unrestricted
    // Wormhole cycle by narrowing the next choice to bioroids.
    return plan(best === -10 && f.id === 'ravana_1_0' ? -9 : best, reason)
  }
}

// A single prompt can include cards, servers, amounts and a decline.
// Apply the more specific card/phase rules before the shared fallbacks.
export function corpChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  if (f?.selected) return skip
  const copied = copiedArrow(x, a, f)
  if (copied) return copied
  if (x.opponent?.list && x.v.focus?.id === 'hakarl_1_0' && x.v.run)
    return bioroidLock(x, f)
  if (a.pickPurpose === 'recover' && cardHints[f?.id ?? '']?.successDamage && lethalResponse(x) === a)
    return plan(79, 'Recover the damage operation while you can still play it this turn.')
  if (x.skirmish) {
    const follow = psiFollowUp(x, a, f)
    if (follow) return follow
    if (x.opponent?.list && a.pickPurpose === 'targetServer' && typeof a.mode === 'string' && !x.v.focus &&
        x.v.corp.other.some(t => t.otherZone === 'resolving' && cardHints[t.id!]?.psi === 'endRun' &&
          !x.v.choices?.some(p => p.source === t.uid))) {
      const server = x.server(a.mode)
      if (server) return plan(psiCover(x, server), 'Protect the server that benefits most.')
    }
  }
  if (x.strategy.planFromDeck && x.opponent?.list) {
    if (cardHints[x.v.focus?.id ?? '']?.scoreTrashInstalled && a.pickPurpose === 'trash' && f &&
        cardHints[f.id!]?.firstAgendaDamage) return skip
    if (a.pickPurpose === 'purge') {
      if (a.answer !== undefined) {
        // Take a free purge even when the remaining counters only buy
        // future options. Heliamphora can make that exchange costly.
        const { value, penalty } = virusValue(x)
        const accept = !penalty || value > 0
        return plan(a.answer === accept ? 10 : 0, accept
          ? 'Clear the viruses while the purge costs no clicks.'
          : 'Avoid a purge that costs more than it prevents.')
      }
      if (f) return plan(counterValue(x, f), 'Remove the counters that matter most next turn.')
    }
    if (a.pickPurpose === 'mode' && cardHints[x.v.focus?.id ?? '']?.clearVirusTarget && a.mode === 'remove-virus')
      return clearOne(x, x.roots.find(isAgenda))
    const choice = research(x, a)
    if (choice) return choice
  }
  const install = advancedInstallChoice(x, a, f)
  if (install) return install
  const recovery = regenesisChoice(x, a, f)
  if (recovery) return recovery
  if (x.hard && f?.id && spec(f).side === 'runner' &&
      (x.v.focus?.id === 'retribution' || a.pickPurpose === 'trash' && historicalIds.has(x.v.focus?.id ?? '')))
    return historicalResource(x, f) ?? retributionTarget(x, f)
  if (x.hard && x.strategy.planFromDeck && f?.id && x.v.corp.hand.includes(f) &&
      (a.discardCount || x.v.focus?.id === 'hansei_review' || a.pickPurpose === 'returnToDeck')) {
    // A card returned to R&D can come back with the missing piece.
    // Avoid throwing away a future scoring route on a permanent discard.
    if (a.pickPurpose === 'returnToDeck' && strandedInstall(x, f))
      return plan(22, 'Keep useful cards while the delayed scoring route lacks a target or ice.')
    // Keep a live accelerator over routine discards, but if forced to
    // choose between it and the agenda itself, keep the agenda.
    if (!isAgenda(f) && costsScore(x, f, a.pickPurpose === 'returnToDeck' ? 'deck' : 'discard'))
      return plan(6, 'Keep the tool that makes the next score possible.')
  }
  if (x.hard && x.strategy.planFromDeck && a.discardCount && f && isAgenda(f) &&
      !has(x.roots, 'regenesis')) {
    // Jackson Howard only gets an automatic stop at his own remote.
    // An uniced Archives breach can finish before he gets priority.
    const capacity = x.roots.reduce((n, t) =>
      t.rezzed && !t.suppressed ? Math.max(n, cardHints[t.id!]?.recycleArchives?.count ?? 0) : n, 0)
    // Turn-end discards stay in HQ until the complete group is chosen.
    // Count the commitments already missing from this menu.
    const c = x.v.corp
    const agendas = c.hand.filter(isAgenda)
    const available = agendas.filter(t => x.v.actions.some(o => o.card === t.uid))
    const picked = agendas.length - available.length
    if (capacity && costsScore(x, f, 'discard')) return skip
    if (capacity && available.length > 1 && picked + c.discard.filter(isAgenda).length < capacity)
      return plan(24 + left(f), 'Keep a scoring target and recycle surplus agendas from Archives.')
  }
  // Two hits can flatline a full grip. Keep the pair ahead of
  // replaceable cards, behind agendas and a live scoring tool.
  if (f?.id === 'end_of_the_line' && a.discardCount && damagePair(x) &&
      x.v.actions.filter(t => t.id === f.id && t.discardCount).length <= 2)
    return plan(7, 'Keep enough damage for the next turn with two tags.')
  // The end-of-turn picker emits selects. Keep one-turn scoring
  // tools ahead of replaceable cards when expanding for a payoff.
  if (f?.id && (a.kind === 'discard' && x.m.corpStyle?.fast ||
      a.discardCount && x.opponent?.list && x.m.corpStyle?.horizontal))
    return plan(20 - keep(x, f), 'Keep scoring tools and agendas.')
  return (
    historicalChoice(x, a, f) ??
    boardChoice(x, a, f) ??
    handChoice(x, a, f) ??
    effectMode(x, a) ??
    paymentOrBid(x, a) ??
    trashOrDecline(x, a, f)
  )
}

function keep(x: Context, t: Face) {
  const id = t.id ?? ''
  if (isAgenda(t)) return 20
  if (cardHints[id]?.protectedRemotePayoff === 'advancement') return 10
  if (spec(t).unique && has(x.roots, id)) return 0
  if (corpTraits.fastAdvance.has(id) && historicalIds.has(id)) return 8
  if (['end_of_the_line', 'oppo_research', 'nanomanagement', 'the_holo_man'].includes(id)) return 8
  if (spec(t).subtypes.includes('transaction') || corpTraits.income.has(id)) return 6
  if (cardHints[id]?.recycleArchives) return 7
  return spec(t).type === 'ice' ? 4 : 2
}

function recoveryPriority(x: Context, f: Face) {
  const { corp: c, servers } = x.v
  const payoff = cardHints[f.id!]?.protectedRemotePayoff
  if (x.opponent?.list && x.m.corpStyle?.horizontal && c.discard.includes(f)) {
    // Recovering the same operation every turn won't power it. Prefer
    // a missing layer while building up, then use the board for income.
    const built = protectedRemotes(x)
    if (payoff === 'advancement' && !has(c.hand, f.id!) && c.clicks > 0) {
      // Price the recovered operation at its current click cost. A
      // pending score trigger can supply the second install for free.
      const free = x.v.focus?.id === 'haas_bioroid_precision_design' &&
        x.roots.some(t => t.id === 'the_powers_that_be' && t.rezzed && !t.suppressed)
      const corp = { ...c, hand: c.hand.concat(f) }
      const after = { ...x, v: { ...x.v, phase: free ? 'choice' as const : 'action' as const, corp } }
      const room = servers.find(s => remote(s) && s.ice.length && !s.root.length) ?? defaultServer
      if (c.hand.some(t => isAgenda(t) && findScoringLine(after, room, t, true)?.uid === f.uid))
        return 31
    }
    if (built < 3 && spec(f).type === 'ice' && !c.hand.some(t => spec(t).type === 'ice')) return 29
    if (built >= 2 && c.credits < 6 && payoff === 'economy' && !has(c.hand, f.id!)) return 28
  }
  if (payoff === 'advancement' && !has(c.hand, f.id!)) return 27
  // Archive recoveries return the card to HQ. Deck searches also use
  // "recover" but have different costs and follow-up choices.
  if (!x.hard || !x.strategy.shared || !c.discard.includes(f)) return keep(x, f)
  // Preserve scoring tools (8+) while favoring a useful defense or
  // refill over extra income. Allow for next turn's mandatory draw.
  if (c.credits >= 10 && !has(c.hand, f.id!)) {
    const nextDraw = Number(!c.clicks)
    if (f.id === 'predictive_planogram' && c.deck - nextDraw >= 5 &&
        c.hand.length + nextDraw <= c.handSize - 2) return 7.5
    if ((spec(f).type === 'ice' || spec(f).type === 'upgrade') &&
        servers.some(s => corpInstall(x, s, f).score >= 6)) return 7
  }
  // A transaction without the forced trash keeps more cover in HQ.
  if (f.id === 'hansei_review' && c.hand.length) return 5
  return keep(x, f)
}

function retributionTarget(x: Context, f: Face): Plan {
  const { v } = x
  const c = v.corp
  // Compare the public rig before and after losing this particular
  // breaker. A second copy or an alternate breaker can keep a route open.
  const without = { ...x, breakers: x.breakers.filter((b) => b.uid !== f.uid) }
  let value = ['conduit', 'medium', 'r_d_interface', 'hq_interface', 'nerve_agent', 'clot'].includes(f.id!) ? 8 : f.id === 'docklands_pass' ? 4 : (spec(f).cost ?? 0) / 3
  if (without.breakers.length < x.breakers.length) {
    for (const server of v.servers) {
      const before = Math.min(10, protection(x, server, c.credits + 2))
      const after = Math.min(10, protection(without, server, c.credits + 2))
      value += (after - before) * (remote(server) ? 2 : 1)
    }
  }
  return plan(value, 'Close a route through your ice or deny repeated extra accesses.')
}

function boardChoice(x: Context, a: Action, f?: Face) {
  const { v } = x
  const source = v.focus?.id
  if (source === 'melies_u_only_the_brightest' && typeof a.mode === 'string' &&
      ['hq', 'rd', 'archives'].includes(a.mode)) {
    const last = v.events?.findLast(e => e.kind === 'successfulRun' && !e.remote)
    const repeat = last?.kind === 'successfulRun' && last.outcome?.server === a.mode
    const pick = ['hq', 'rd', 'archives'][x.m.bluffSlot ?? 0]
    const empty = a.mode === 'archives' && !v.corp.discard.some(isAgenda)
    return plan(Number(repeat) + Number(a.mode === pick) - 0.4 * x.server(a.mode)!.ice.length -
      (empty ? 0.6 : 0), 'Vary your prediction and favor recently attacked or lightly defended centrals.')
  }
  if (source === 'trieste_model_bioroids' && f && f.uid === v.run?.ice)
    return plan(20, 'Protect the bioroid the Runner is about to encounter.')
  if (source === 'prana_condenser' && a.answer && v.incomingDamage &&
      v.incomingDamage.amount > v.runner.hand.length) return skip
  if (x.hard && a.pickPurpose === 'install' && f && v.runner.scored.includes(f) && recoverable(x, f, true))
    return plan(50, 'Recover the agenda you can score immediately.')
  if (f?.id && spec(f).type === 'operation' && (a.pickPurpose === 'playOperation' || a.pickPurpose === 'install')) {
    if (unsafeOperation(x, f.id)) return skip
    if (f.id === 'flood_the_market') return x.roots.some(isAgenda) ? plan(20, acceleration) : skip
    return plan(keep(x, f), 'Use the free operation while it is available.')
  }
  if (a.pickPurpose === 'install' && a.server && v.focus?.id) {
    const s = a.server === 'new' ? defaultServer : x.server(a.server)
    if (!s) return
    const pick = corpInstall(x, s, v.focus)
    // If the effect forced an otherwise undesirable agenda install, pick
    // the safest offered destination. Don't overwrite another agenda.
    if (isAgenda(v.focus) && pick.score < 0 && !s.root.some(isAgenda)) {
      // This prompt names the agenda, not the effect supplying the
      // install. Keep a possible free Flood live without replacing an
      // engine or losing the counter from a newly occupied server.
      if (x.opponent?.list && !s.root.length && has(v.corp.hand, 'flood_the_market') &&
          protectedRemotes(x) + Number(!!s.ice.length) >= left(v.focus))
        return plan(s.ice.length ? -1 : -2, 'Preserve the defended remotes for advancement.')
      return plan(
        -50 + Math.min(25, protection(x, s, v.corp.credits)) + (has(s.root, 'the_holo_man') ? 12 : 0),
        protect,
      )
    }
    return pick
  }
  if (source === 'perfect_recall' && f && v.corp.hand.includes(f)) {
    const s = x.server(v.run?.server)
    return s && recallAgenda(x, s) === f ? plan(15, protect) : skip
  }
  if (source === 'nanisivik_grid' && f && iceEffects(f).some(effect => effect?.end === 'run'))
    return plan(15, 'Resolve a subroutine that ends this run.')
  if (source === 'brasilia_government_grid' && f)
    return plan(15 - (spec(f).cost ?? 0), 'Derez the least expensive ice for a strength boost.')
  if (a.pickPurpose === 'moveUpgrade' && typeof a.mode === 'string') {
    const s = x.server(a.mode)
    if (source === 'adrian_seis' || source === 'vovo_ozetti' || source === 'isaac_liberdade') {
      const target = s ?? v.servers.find(t => t.root.some(p => p.uid === v.focus?.uid))
      if (target) return plan(movePriority(x, target, source) + (s ? 0 : 0.1), 'Protect the server that benefits most.')
    }
    if (!s) return
    if (source === 'the_holo_man' && (s.root.some(isAgenda) || (remote(s) && s.ice.length && !s.root.length)))
      return plan(10, 'Move the upgrade to your scoring server.')
    return skip
  }
  if (
    f?.id &&
    a.pickPurpose === 'install' &&
    spec(f).side === 'corp' &&
    !x.roots.includes(f) &&
    ['ice', 'asset', 'agenda', 'upgrade'].includes(spec(f).type)
  ) {
    if (source === 'a_teia_ip_recovery' && a.fixedServer) {
      if (isAgenda(f)) return skip
      const other = x.server(a.fixedServer) ?? defaultServer
      if (spec(f).type === 'ice')
        return plan(7 + iceThreat(x, f, other) * 0.2, 'Use this free install to protect a second remote.')
      if (spec(f).type === 'asset' && other.root.some((t) => spec(t).type !== 'upgrade')) return skip
      if (!has(other.root, f.id)) return plan(5, 'Build the second remote without a click.')
      return skip
    }
    if (isAgenda(f) && source === 'warm_reception') return skip
    if (a.fixedServer) {
      const s = x.server(a.fixedServer) ?? defaultServer
      // An inward install can stop the current run. Ordinary placement
      // would penalize this server for already having a layer of ice.
      if (a.serverInstall?.inwardFrom) {
        const canRez = (spec(f).cost ?? 0) <= v.corp.credits
        return plan(2 + (canRez ? 10 : 0) + iceThreat(x, f, s), 'Install another piece of ice in the path of this run.')
      }
      return corpInstall(x, s, f)
    }
    const locations = [...v.servers, defaultServer].filter(
      (t) => remote(t) || !['asset', 'agenda'].includes(spec(f).type),
    )
    const best = locations.reduce((best, t) => {
      const play = corpInstall(x, t, f)
      return play.score > best.score ? play : best
    }, skip)
    if (best.score < 24 && a.deckPosition && exposesTop(x, a.deckPosition)) return skip
    return best
  }
  if (f?.id && a.pickPurpose === 'removeAdvancement')
    return isAgenda(f) ? skip : plan(2, 'Move a spare counter without delaying an agenda.')
  if (f?.id && a.pickPurpose === 'advance' && spec(f).type === 'ice' && !counters(f) &&
      v.servers.some(s => s.ice.includes(f) && s.root.some(t => t.id === 'cayambe_grid' && t.rezzed)))
    return plan(5, 'Advance another ice to raise the cost of passing Cayambe Grid.')
  if (f?.id && a.pickPurpose === 'advance') {
    return isAgenda(f) && left(f) > 0
      ? plan(22, 'Complete your scoring requirement first.')
      : plan(
          spec(f).side !== 'corp' || isAgenda(f) ? -1 : f.id === 'pharos' || trap(f) ? 3 : 1,
          'Advance a card that can use the counters.',
        )
  }
}

function damagePair(x: Context) {
  const list = x.v.decklist
  return !!x.opponent?.list && !!list?.oppo_research && list.end_of_the_line >= 2
}

function handChoice(x: Context, a: Action, f?: Face) {
  const source = x.v.focus?.id
  const { v } = x
  const c = v.corp
  if (source === 'svyatogor_excavator' && a.pickPurpose === 'trash' && f)
    return expendable(x, f) ? plan(3, 'Trade an unused asset for credits.') : skip
  if (source === 'plutus' && f && c.hand.includes(f))
    return isAgenda(f) ? skip : plan(16 - keep(x, f), protect)
  if (source === 'kingmaking' && a.pickPurpose === 'draw')
    return plan(10 - Math.abs(Number(a.mode) - Math.min(3, Math.max(0, c.deck - 1))),
      'Draw to find a small agenda and leave a card for the next mandatory draw.')
  if (source === 'gaslight' && f?.id && damagePair(x)) {
    const held = c.hand.filter(t => t.id === 'end_of_the_line').length
    if (f.id === 'end_of_the_line' && held < 2)
      return plan(21, 'Prepare enough damage to flatline the Runner on a tagged turn.')
    if (held && f.id === 'public_trail' && !has(c.hand, f.id))
      return plan(20, 'Pair your damage operation with a source of tags.')
  }
  if (source === 'malapert_data_vault' && f?.id) {
    if (f.id === 'end_of_the_line' && (!has(c.hand, f.id) || (v.runner.tags ?? 0) >= 2))
      return plan(21, 'Find a damage operation to punish the next tag.')
    if (has(c.hand, 'end_of_the_line') && f.id === 'public_trail' && !has(c.hand, f.id))
      return plan(20, 'Pair your damage operation with a source of tags.')
    return plan(keep(x, f), 'Search for a useful card.')
  }
  if (source === 'federal_fundraising' && a.pickPurpose === 'order' && f?.id) {
    // Position 1 will be drawn. With an optional draw and the mandatory
    // draw, a card left third can still be installed from R&D by Epiphany.
    if (c.identity.id === 'epiphany_analytica_nations_undivided' && counters(c.identity, 'power') &&
        has(x.roots, 'the_holo_man') && isAgenda(f))
      return plan(f.id === 'kingmaking' ? -4 : cardHints[f.id]?.outsideHQBonus ? -3 : -(spec(f).points ?? 0),
        'Leave a scoring target below your draws for Epiphany.')
    const weight =
      f.id === 'the_holo_man' && !has(x.roots, f.id)
        ? 28
        : f.id === 'working_prototype'
        ? 25
        : cardHints[f.id]?.outsideHQBonus && counters(c.identity, 'power')
        ? 0
        : isAgenda(f)
        ? 15
        : keep(x, f)
    return plan(weight, 'Order the top of R&D for a fast score.')
  }
  if (source === 'warm_reception' && a.pickPurpose === 'derez' && f) return skip
  if (cardHints[source ?? '']?.predictRDType && a.pickPurpose === 'mode') {
    if (x.rd?.[0]) return plan(cards[x.rd[0]].type === a.mode ? 20 : 0, 'Name the type you saw on top of R&D.')
    const known = [
      ...x.roots,
      ...v.servers.flatMap((t) => t.ice),
      ...c.hand,
      ...c.discard,
      ...c.scored,
      ...v.runner.scored,
    ]
    const count = Object.entries(v.decklist ?? {}).reduce(
      (total, [id, n]) => total + (cards[id]?.type === a.mode ? n : 0),
      0,
    )
    return plan(
      count - known.filter((t) => spec(t)?.type === a.mode).length,
      'Predict the most common type still in R&D.',
    )
  }
  const recycle = cardHints[source ?? '']?.recycleAdvance
  if (recycle && f && (a.pickPurpose === 'trash' || a.pickPurpose === 'recycle')) {
    // All HQ selections move at once. Count both the commitments still
    // in hand and the eligible agendas already waiting in Archives.
    const target = x.roots.find(isAgenda)
    if (x.opponent?.list && target && v.active === 'corp' && !v.run) {
      const payment = recyclingPlan(x, target, recycle)
      const keep = a.pickPurpose === 'trash' ? payment.fromHand : payment.fromArchives
      return keep.includes(f) ? plan(16, 'Recycle only the agendas needed for this score.') : skip
    }
    if (x.strategy.conserve && a.pickPurpose === 'trash') {
      if (x.hard && v.run?.server === 'hq')
        return hqRescue(x, recycle).includes(f) ? plan(16, protect) : skip
      const picked = c.hand.filter(t => isAgenda(t) && v.pickProgress?.picked.includes(t.uid)).length
      const limit = x.hard && x.strategy.planFromDeck ? Math.min(recycle, target ? left(target) : 0) : recycle
      if (picked + c.discard.filter(t => t.facedown && isAgenda(t)).length >= limit) return skip
    }
    return plan(isAgenda(f) ? 16 : -2, 'Recycling agendas gives immediate advancement counters.')
  }
  if (f?.id && a.pickPurpose === 'recover')
    return plan(recoveryPriority(x, f), 'Retrieve the card most useful for your next score.')
  if (a.pickPurpose === 'recycle' && f?.id) {
    if (x.opponent?.list && isAgenda(f) && c.hand.includes(f) && v.run?.server === 'hq' &&
        !cardHints[v.runSource?.id!]?.skipsCentralAccess && !cardHints[v.runSource?.id!]?.alternateAccess) {
      const hq = x.server('hq')!
      const before = x.strategy.breach(hq)!.win
      const after = agendaRisk(v, hq, centralAccesses(v, hq), f)!.win
      if (before > after && (before === 1 || !costsScore(x, f, 'shuffleHQ')))
        return plan(24 + before - after, 'Remove the agenda that most reduces the chance of losing this breach.')
    }
    if (source === 'sleipnir' && c.hand.includes(f)) return skip
    if (x.hard && x.strategy.planFromDeck && c.hand.includes(f) && costsScore(x, f, 'shuffleHQ')) return skip
    if (isAgenda(f)) return plan(20, protect)
    if (c.discard.includes(f)) return plan(keep(x, f), funds)
    return plan(12 - keep(x, f), funds)
  }
  if (source === 'cohort_guidance_program' && a.pickPurpose === 'trash' && f?.id) {
    if (x.strategy.conserve) {
      if (c.discard.includes(f)) {
        if (!x.roots.some(t => isAgenda(t) && left(t) > 0)) return skip
        return plan(isAgenda(f) ? 18 : 22, 'Advance without revealing an agenda if possible.')
      }
      // Each copy resolves separately, before the mandatory draw.
      if (c.deck <= 2 || isAgenda(f)) return skip
      // The last tag can pay for the second operation only. Preserve
      // both parts of a live finish before trading a card for a draw.
      if (cardHints[f.id]?.tagDamage && c.hand.some(t =>
        lethalTagDamage(x, t, 'now') || lethalTagDamage(x, t, 'fund'))) return skip
    }
    if (c.discard.includes(f))
      return plan(x.roots.some(isAgenda) ? 22 : 0, 'Use a card in Archives for a free advancement.')
    return plan(isAgenda(f) ? -1 : 16 - keep(x, f), funds)
  }
  if (f?.id && a.pickPurpose === 'returnToDeck') return plan(19 - keep(x, f), protect)
}

function effectMode(x: Context, a: Action) {
  const { v } = x
  const c = v.corp
  const { mode } = a
  const source = v.focus?.id
  if (v.run && a.subEffect?.end)
    return plan(a.subEffect.end === 'run' ? 15 : 14, 'Stop the Runner before access.')
  if (a.pickPurpose !== 'mode') return
  if (source === mirrormorph && mode === 'action') {
    if (x.hard) return bonusAction(x)
    if (x.roots.some(isAgenda)) return plan(10, 'Take another action to advance or protect your installed agenda.')
  }
  if (source === 'mindscaping') {
    const hit = lethalTagDamage(x, v.focus!, 'paid') || spendsLastTurns(x, 1)
    return plan(hit === (mode === 'deal-net-damage-per-tag-up-to-3') ? 12 : 0, hit ? damage : funds)
  }
  if (source === 'fully_operational' || source === 'red_level_clearance' || source === 'nbn_reality_plus') {
    if (mode === 'gain-1-click') return plan(13, 'Recover the click first.')
    // Once funded, look for the missing half of a fast score. Allow
    // one card per remaining click and one extra since draws come in pairs.
    const dig = source === 'fully_operational' && x.opponent?.list && x.strategy.expandRemotes &&
      v.decklist?.flood_the_market && c.credits >= 10 &&
      (!c.hand.some(isAgenda) || !has(c.hand, 'flood_the_market'))
    const draw = c.deck >= 5 && c.hand.length + 2 <= c.handSize + (dig ? c.clicks + 1 : 0) && c.credits >= 6
    const best = draw ? mode === 'draw' || mode === 'draw-2-cards' : mode === 'gain' || mode === 'gain-2-credits'
    return plan(best ? 10 : 1, funds)
  }
  if (source === 'predictive_planogram') {
    // Leave enough cards for compulsory draws after taking three.
    if (x.hard && c.deck < 5)
      return plan(mode === 'gain' ? 8 : 0, 'Take credits to keep R&D from running out.')
    if (mode === 'draw-gain' || mode === 'gain-draw')
      return plan(12, 'Take both benefits while the Runner is tagged.')
    const draw = x.hard && c.credits >= 7 && c.hand.length <= c.handSize - 2
    return plan(
      (mode === 'draw') === draw ? 8 : 1,
      draw ? 'Refill HQ to find defenses and make agendas harder to steal.' : funds,
    )
  }
  if (source === 'bigger_picture') return plan(mode === 'take' && v.runner.credits >= 4 ? 9 : 3, funds)
}

function paymentOrBid(x: Context, a: Action) {
  const numeric = a.mode
  if (typeof numeric !== 'number') return
  const { v } = x
  const source = v.focus?.id
  const c = v.corp
  if (a.pickPurpose === 'removeTags') {
    // Bigger Picture takes up to five credits per tag. Preserve surplus tags.
    const needed = Math.ceil(v.runner.credits / 5)
    return plan(-Math.abs(needed - numeric), funds)
  }
  if (a.pickPurpose === 'recoverAgenda')
    return plan(
      v.runner.scored.some(t => spec(t)?.points === numeric && (!x.hard || recoverable(x, t))) ? numeric + 3 : -1,
      'Recover a stolen agenda.',
    )
  if (source === 'phat_gioan_baotixita') return plan(numeric + 2, damage)
  if (source === 'reduced_service') {
    const site = v.servers.find(s => s.root.some(t => t.uid === v.focus?.uid))
    if (site) return plan(-Math.abs(numeric - serviceCounters(x, site, c.credits)), funds)
  }
  if (a.pickPurpose === 'psiBid') {
    const n = x.v.actions.length
    // Vary the bid using observations, never the opposing secret choice.
    return plan(
      numeric === (c.credits + v.turn + c.hand.length) % Math.max(n, 1) ? 4 : 1,
      'Keep your secret bid hard to predict.',
    )
  }
}

function trashOrDecline(x: Context, a: Action, f?: Face) {
  const source = x.v.focus?.id
  const { v } = x
  const c = v.corp
  if (x.hard && cardHints[source ?? '']?.trashToStop && a.pickPurpose === 'trash' && f) {
    const attacked = x.server(v.run?.server)
    if (attacked) return plan(-bioroidCost(x, attacked, f), 'Keep the ice that will cost the Runner the most on a second run.')
  }
  if (source === 'sacrifice_zone_expansion' && a.answer && v.runner.hand.length > 1)
    return skip
  if (source === 'anoetic_void' && a.answer) {
    const attacked = x.server(v.run?.server)
    return attacked && useVoid(x, attacked) ? plan(15, protect) : skip
  }
  const capacity = cardHints[source ?? '']?.trashThenRecycle
  if (x.hard && capacity && a.pickPurpose === 'trash' && f?.id) {
    // Keep a scoring target and leave room for agendas already in Archives.
    const agendas = c.hand.filter(isAgenda)
    const available = agendas.filter(t => !v.pickProgress?.picked.includes(t.uid))
    const committed = agendas.length - available.length
    if (x.strategy.planFromDeck && costsScore(x, f, 'deck')) return skip
    if (isAgenda(f) && agendas.length - committed > 1 && c.discard.filter(isAgenda).length + committed < capacity)
      return plan(6 - (spec(f).points ?? 0), protect)
    return skip
  }
  if (a.pickPurpose === 'forfeit') {
    if (a.answer && source === 'posted_bounty' && !v.runner.tags && c.points < c.goal) {
      const tagged = { ...x, v: { ...v, runner: { ...v.runner, tags: 1 } } }
      if (c.hand.some(t => lethalTagDamage(tagged, t, 'now'))) return plan(30, damage)
    }
    if (a.answer) return skip
    // Once committed to a rez such as Archer, pay with the smallest
    // agenda. Break ties by keeping unspent counters and ongoing effects.
    if (f && c.scored.includes(f) && historicalIds.has(source ?? ''))
      return plan(10 - (spec(f).points ?? 0) - (counters(f, 'agenda') || f.scoreEffect ? 0.5 : 0), protect)
  }
  if (
    f?.id &&
    spec(f).side === 'corp' &&
    (a.pickPurpose === 'trash' || a.pickPurpose === 'replace') &&
    !['hansei_review', 'moon_pool'].includes(source ?? '')
  )
    return plan(16 - keep(x, f), protect)
  if (a.answer && a.pickPurpose === 'draw') {
    if (c.deck <= 2) return skip
    const filter = cardHints[source ?? '']?.optionalStartFilter
    if ((x.hard || x.strategy.conserve) && filter) {
      if (preserveArchives(x) || c.deck <= filter.look + 1) return skip
      // A full HQ can wait. With only a few activations left in R&D,
      // dig only when both the kept cards and the mandatory draw fit.
      if (x.strategy.conserve && (c.hand.length >= c.handSize ||
          (c.deck <= 3 * filter.look && c.hand.length + filter.keep + 1 > c.handSize))) return skip
    }
    // Recheck after each payout. The mandatory draw can fill the last
    // slot in HQ, and ordering R&D is useful even if we decline to draw.
    if (x.strategy.conserve && cardHints[source ?? '']?.optionalStartDraw && c.hand.length + 2 > c.handSize)
      return skip
  }
  // The pilot has no plan to expend Descent from HQ. Taking it back
  // only makes the same layer attractive to install and rez again.
  if (source === 'descent' && a.answer === false &&
      (x.skirmish || x.hard && x.strategy.shared && v.decklist?.cayambe_grid))
    return plan(12, 'Keep Descent in play to protect this server.')
  if (source === 'clearinghouse' && a.answer && !fireClearinghouse(x, v.focus)) return skip
}
