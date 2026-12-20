import { supportAbility, supportChoice, supportValue } from './rigSynergy.ts'
import { cardHints } from '../../registry.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { runnerTraits } from '../traits.ts'
import { estimatedLink } from '../trace.ts'
import { breakCost, remaining, supports } from '../encounters.ts'
import { counters, has, plan, remote, skip, spec, strength } from '../shared.ts'
import { projectedPayout } from './payout.ts'
import { archiveHazard, availableDraws } from './grinder.ts'

const income = 'Fund the next install or run with fewer clicks.'
const tools = 'Prefer useful tools and breakers for the ice already on the table.'

export function rigPayoff(x: Context, id: string) {
  const h = cardHints[id]
  if (!h) return
  const { v } = x, r = v.runner
  if (h.capacityPerPoint && r.points) return 10
  if (h.passiveCredits || h.runClickIncome || h.firstRunTrashDiscount) {
    const active = v.rig.filter(t => !t.suppressed && !t.facedown)
    const openingRun = active.some(t => runnerTraits.runFirst.has(t.id!))
    // With a mandatory opening run even a discounted trash cost or
    // an encounter paid in clicks can fund the rest of the turn.
    if (h.firstRunTrashDiscount && openingRun) return 8 + h.firstRunTrashDiscount
    if (h.runClickIncome && active.some(t => cardHints[t.id!]?.oncePerTurnBreakClicks)) return 8 + h.runClickIncome
    const flow = h.passiveCredits
    if (flow) {
      if (flow.successOrTrash && !x.m.success && !v.successfulRun) return -1
      if (flow.unusedMU && (r.maxMemory ?? 4) - (r.memory ?? 0) < flow.unusedMU) return 2
      return (openingRun ? 8 : 6) + flow.amount
    }
  }
  if (h.handPerCopy) return r.handSize < 5 ? 7 :
    Math.min(6, 2.5 + h.handPerCopy * (1 + 2 * v.rig.filter(t => t.id === id).length))
  if (h.freeProgramSlots) return r.hand.some(t => (spec(t)?.memory ?? 0) >= 2) &&
    (r.maxMemory ?? 4) - (r.memory ?? 0) <= 2 ? 5 + h.freeProgramSlots : 2
  if (h.sacrificeForClicks) return (r.maxMemory ?? 4) - (r.memory ?? 0) >= (cards[id].memory ?? 0) ?
    2 + h.sacrificeForClicks : 2
  if (h.shareVirus) return Math.min(8, 2 + 2 * v.rig.filter(t => spec(t)?.subtypes.includes('virus')).length)
  if (h.hardwareProtectionCost) return r.credits >= h.hardwareProtectionCost &&
    v.rig.some(t => spec(t)?.type === 'hardware' && (spec(t)?.cost ?? 0) > h.hardwareProtectionCost!) ? 4 : 1
  if (h.rdVirusScoreTaxAt) return !x.server('rd')?.ice.length && v.corp.points < 5 ? 9 - h.rdVirusScoreTaxAt : 2
  if (h.zeroTrace) return v.servers.some(s => s.ice.some(t => spec(t)?.subtypes.includes('tracer'))) ? 5 : 2
  if (h.approachExpose || h.punishPassUnrezzed) return v.servers.some(s => s.ice.some(t => !t.rezzed)) &&
    (h.approachExpose || v.corp.credits < 4) ? 5 : 2
  if (h.freeInstallPerPower) return r.hand.some(t => spec(t)?.type !== 'event' && (spec(t)?.cost ?? 0) >= 2) ? 5.7 : 2
  if (h.swapEncounter) return v.servers.some(s => s.ice.some((t, i) => i > 0 &&
    spec(t)?.subtypes.includes(h.swapEncounter!.subtype))) ? 5 : 1
  if (h.redirectMatchingIce) return v.servers.some(s => s.ice.some(t => t.rezzed &&
    v.servers.some(other => other !== s && other.ice.some(u => u.rezzed && u.id === t.id)))) ? 5 : 1
  if (h.utilityMemory || h.virusHost) {
    const eligible = (f: Face) => {
      const q = spec(f)
      if (f.id === id || !q?.memory) return false
      const virus = q.subtypes.includes('virus')
      return h.virusHost ? virus && q.memory <= (h.virusHost.maxMemory ?? Infinity) :
        !virus && !q.subtypes.includes('icebreaker')
    }
    if (!r.hand.some(eligible) && !(h.utilityMemory && v.rig.some(eligible))) return 1
    return (r.maxMemory ?? 4) - (r.memory ?? 0) < 2 ? 7.2 : h.virusHost ? 5.5 : 2
  }
  if (h.revealDrawCost) return r.credits >= 5 + h.revealDrawCost ? 6 - h.revealDrawCost : 2
  if (h.removeArchives) return v.corp.discard.some(f => archiveHazard(f.id!)) ? 6 + h.removeArchives / 2 : 3
  if (h.reorderStackPerCredit) return r.deck >= 4 ? 3.8 + h.reorderStackPerCredit / 2 : 1
  if (h.trashForRezTax) return v.corp.credits < 4 + h.trashForRezTax ? 5.5 : 2
  if (h.boostPerLink) return Math.min(7, 1 + 2 * h.boostPerLink * estimatedLink(v))
  if (h.peekAfterRD) return 7 - h.peekAfterRD * 0.8
  if (h.paidProgramInstall !== undefined) return r.hand.some(t => t.id !== id && spec(t)?.type === 'program') ? 5.4 : 3
  if (h.counterPayout) {
    const limit = r.handSize - (h.counterPayout.handPenalty ?? 0)
    if (h.counterPayout.handPenalty && (limit < 1 || limit < 2 && (r.tags || spec(v.corp.identity).faction === 'jinteki')))
      return -15
    return r.credits < 10 ? 7.1 : 4
  }
  if (h.economyAction?.drawPerPower || h.economyAction?.fromCounters && !h.economyAction.repeat && h.economyAction.credits >= 3)
    return r.credits < 10 ? 7.6 : 5
  if (h.delayedRunReward) return v.corp.points < v.corp.goal - 2 ? 6 : 2
  if (h.damageDraw && r.deck > 3 && spec(v.corp.identity).faction === 'jinteki') return 5 + h.damageDraw
  if (h.iceRezDraw || h.rezTax || h.cheapIceDemolition) {
    const unrezzed = v.servers.some(s => (!h.cheapIceDemolition || !remote(s)) && s.ice.some(f => !f.rezzed))
    if (!unrezzed) return 2.5
    if (h.cheapIceDemolition) return r.handSize >= 4 && r.hand.length >= 3 ? 5.7 : -2
    return h.iceRezDraw ? 4 + h.iceRezDraw : 6.5
  }
  if (h.powerRun) return r.handSize >= 3 && x.breakers.length ? 6.8 : 3
  if (h.runCredit === 'any') return 6.5 + Math.min(r.points, 4) / 3
  if (h.cycleHand) return r.deck > 5 ? 6.2 : 2
  if (h.heapDiscount) return !r.identity.suppressed && cardHints[r.identity.id!]?.installHeapFaction ? 8.4 : 5.8
  if (h.stealBonus) return 7.5
  if (h.bottomAccess || h.trashFirstRD) return v.corp.deck ? 7.2 : 0
  if (h.scoreWithPower || h.trashCentralIncome || h.firstRunTrashDiscount) return 6.2
  if (h.trashInstalledForAccess) return v.rig.length >= 3 ? 6.4 : 3
  if (h.strengthenSubtype || h.weakenInfected || h.trashToInfect) {
    const match = (id: string) => h.strengthenSubtype ? cards[id]?.subtypes.includes(h.strengthenSubtype) :
      cardHints[id]?.infectToBreak !== undefined
    return v.rig.some(t => match(t.id!)) ? 7.3 : r.hand.some(t => match(t.id!)) ? 5.1 :
      h.strengthenSubtype ? 1 : 4.8
  }
  const support = supportValue(x, id)
  if (support !== undefined) return support
  if (h.handLimit && h.handLimit >= 3 && r.handSize <= 4) return 7.4
}

// Evaluate a counter by the payment it saves on a live route. Removing
// the last mark can strand a breaker. Extra marks usually cost less.
function markValue(x: Context, f: Face) {
  if (spec(f)?.type !== 'ice' || !f.rezzed) return 0
  const fees = x.breakers.filter(b => supports(b.id!, f)).map(b => cardHints[b.id!]?.infectToBreak ?? 0)
  return Math.max(0, ...fees)
}

function infectionChoice(x: Context, a: Action, f?: Face) {
  const source = x.v.focus
  const hint = cardHints[source?.id ?? '']
  if (!source || !(hint?.trashToInfect || hint?.virusTarget) || a.kind !== 'select' || !f) return
  const count = counters(f, 'virus')
  const discount = hint.trashToInfect && x.v.runner.hand.some(t => t.uid === source.uid)
  if (discount) return plan(count > 1 ? 9 : 4 - 2 * markValue(x, f), tools)
  return plan(count ? 0 : Number(spec(f)?.type === 'ice') + markValue(x, f) + Number(f.uid === x.v.run?.ice), tools)
}

export function payoffAbility(x: Context, a: Action, f: Face) {
  const h = cardHints[f.id!], r = x.v.runner
  if (!h || a.kind !== 'ability') return
  if (h.freeInstallPerPower) return r.hand.some(t => spec(t)?.type !== 'event' &&
    !has(x.v.rig, t.id!) && (spec(t)?.cost ?? 0) >= 2 && spec(t)!.cost! <= counters(f, 'power'))
    ? plan(11, tools) : skip
  if (h.reorderStackPerCredit) return !x.v.run && x.v.active === 'runner' && r.deck > 1 &&
    r.clicks && r.hand.length < r.handSize && !x.m.usedTools?.includes(f.uid) ? plan(7, tools) : skip
  if (h.trashForRezTax) {
    const ice = x.face(x.v.run?.ice)
    return ice && !ice.rezzed && x.v.corp.credits < 5 + h.trashForRezTax ? plan(15, tools) : skip
  }
  if (h.boostPerLink) return x.breakers.some(t => boostHelps(x, t, h.boostPerLink!)) ? plan(25, tools) : skip
  if (h.clickExpose) {
    return r.clicks > 1 && !x.m.usedTools?.includes(f.uid) &&
      x.roots.some(t => !t.id && counters(t)) ? plan(8, tools) : skip
  }
  if (h.scoreWithPower && counters(f, 'power') >= h.scoreWithPower)
    return plan(r.points + 1 >= r.goal ? 99 : 20, 'Use the optional effect this card offers.')
  if (h.trashToInfect) {
    const ice = x.face(x.v.run?.ice)
    if (ice && !counters(ice, 'virus') && markValue(x, ice) && (r.maxMemory ?? 4) > (r.memory ?? 0))
      return plan(15, tools)
    return skip
  }
  const support = supportAbility(x, f)
  if (support) return support
  const gain = projectedPayout(f)
  if (gain?.drawPerPower) {
    const n = Math.min(gain.draw ?? 0, r.deck, availableDraws(x), Math.max(0, r.handSize + r.clicks - gain.clicks - r.hand.length))
    return plan(n + gain.credits >= 5 && !r.tags && (r.credits < 10 || n >= 3) ? 8.4 : 1, income)
  }
  if (gain?.fromCounters && !gain.repeat && gain.credits >= 3 && (!gain.mode || gain.mode === a.abilityMode))
    return plan(r.credits < 13 ? 7.7 : 3, income)
}

export function centralStep(x: Context, s: Server) {
  const id = x.v.runner.identity
  if (id.suppressed || !cardHints[id.id!]?.centralCycle || s.id !== 'rd' && s.id !== 'hq' ||
      x.m.reached?.hq || x.m.reached?.rd || x.v.centralRuns?.some(t => t === 'rd' || t === 'hq')) return 0
  return counters(id, 'power') + 1
}

function boostHelps(x: Context, t: Face, perLink: number) {
  const ice = x.face(x.v.run?.ice), server = x.server(x.v.run?.server)
  if (!ice?.rezzed || !remaining(ice)?.length || !supports(t.id!, ice) || strength(t) >= strength(ice)) return false
  const boosted = { ...t, strength: strength(t) + perLink * estimatedLink(x.v) }
  return breakCost(x, boosted, ice, server) < breakCost(x, t, ice, server)
}

export function payoffChoice(x: Context, a: Action, f?: Face) {
  const { v } = x, r = v.runner, h = cardHints[v.focus?.id ?? '']
  if (h?.firstSuccessLookRD && a.answer) return plan(9, tools)
  if (h?.swapEncounter && f && v.run) {
    const row = x.server(v.run.server)?.ice
    return row?.[row.findIndex(t => t.uid === v.run!.ice) - 1]?.uid === f.uid ? plan(18, tools) : skip
  }
  if ((h?.zeroTrace || h?.punishPassUnrezzed) && a.answer !== undefined)
    return a.answer ? plan(9, tools) : skip
  if (h?.approachExpose && a.answer !== undefined) {
    const ice = x.face(v.run?.ice)
    if (ice && !ice.id && !ice.seenId) return a.answer ? plan(9, tools) : skip
  }
  if (h?.revealDrawCost && a.answer !== undefined)
    return plan(a.answer === (r.credits >= 5 + h.revealDrawCost && v.corp.hand.length <= 6) ? 8 : 0, tools)
  if (h?.trashForRezTax && f && a.kind === 'select')
    return plan(f.uid === v.run?.ice ? 12 : 0, tools)
  if (h?.boostPerLink && f && a.kind === 'select')
    return plan(boostHelps(x, f, h.boostPerLink) ? 12 : 1, tools)
  if (h?.removeArchives && a.answer !== undefined) {
    const target = v.actions.find(t => t.knownTarget)?.knownTarget
    const remove = !!target && cards[target]?.type !== 'agenda' &&
      (!!archiveHazard(target) || !v.corp.discard.some(t => archiveHazard(t.id!)))
    return plan(a.answer === remove ? 9 : 0, 'Check Archives.')
  }
  if (h?.reorderStackPerCredit) {
    if (a.amountOffer) {
      const desired = Math.max(1, Math.min(r.credits - 3, Math.ceil(3 / h.reorderStackPerCredit)))
      return plan(8 - Math.abs(a.amountOffer.value - desired), tools)
    }
    if (a.answer !== undefined) {
      const last = v.events?.findLast(e => e.kind === 'reveal' && e.side === 'runner' && e.from === 'deck')
      const top = last?.kind === 'reveal' ? last.ids?.[0] : undefined
      const bottom = !!top && (has(v.rig, top) || has(r.hand, top))
      return plan(a.answer === bottom ? 9 : 0, tools)
    }
  }
  return supportChoice(x, a, f) ?? infectionChoice(x, a, f)
}
