import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakCost, supports } from '../encounters.ts'
import { counters, has, isAgenda, plan, skip, spec, strength } from '../shared.ts'
import { breakerValue, installValue } from './cards.ts'
import { archivesDamage } from './grinder.ts'
import { pointsInReach } from './prizes.ts'

const setup = 'Prefer useful tools and breakers for the ice already on the table.'
const mill = 'A single successful breach lets you check every card in Archives.'
const tools = (x: Context) => x.v.rig.filter(t => !t.facedown && !t.suppressed)
const refunded = (x: Context) => tools(x).some(t => cardHints[t.id!]?.refundLostClick)

// Only grant the strength to one physical breaker. A fixed breaker
// crossing the threshold is worth more than saving a single pump.
function boostValue(x: Context, b: Face, amount: number) {
  const boosted = { ...b, strength: strength(b) + amount }
  let gain = 0
  for (const s of x.v.servers) for (const ice of s.ice) {
    if (!ice.rezzed || !supports(b.id!, ice)) continue
    const before = breakCost(x, b, ice, s), after = breakCost(x, boosted, ice, s)
    if (after < before) gain = Math.max(gain, Math.min(5, before - after))
  }
  return gain
}

export function supportValue(x: Context, id: string) {
  const { v } = x, r = v.runner, c = v.corp, h = cardHints[id]
  if (!h) return
  if (h.attachedStrength) {
    const { amount, hostsBreaker } = h.attachedStrength
    if (hostsBreaker) return r.hand.some(t => spec(t)?.subtypes.includes('icebreaker') &&
      !spec(t).subtypes.includes('ai')) ? 8.3 : 4
    return 3.8 + Math.max(0, ...x.breakers.map(b => boostValue(x, b, amount)))
  }
  if (h.subtypeMemory) {
    const { subtype, amount } = h.subtypeMemory
    const use = [...r.hand, ...tools(x)].reduce((n, t) => n +
      (spec(t)?.subtypes.includes(subtype) ? spec(t).memory ?? 0 : 0), 0)
    return use ? ((r.maxMemory ?? 4) - (r.memory ?? 0) < 2 ? 6 : 3) + Math.min(use, amount) / 2 : 1
  }
  if (h.enhancesSubtype) {
    const held = r.hand.filter(t => spec(t)?.subtypes.includes(h.enhancesSubtype!)).length
    const live = tools(x).filter(t => spec(t)?.subtypes.includes(h.enhancesSubtype!)).length
    if (h.clickLossPerTurn && !refunded(x)) return held >= 3 ? 5 : -2
    return held + live ? Math.min(7.4, 4.2 + held + live / 2) : 1
  }
  if (h.handLimit && !h.selfCore && (h.clickLossPerTurn || h.handLimit === 2)) {
    if (h.clickLossPerTurn && !refunded(x) && r.handSize >= 4) return 1
    return r.handSize < 4 || r.hand.length >= r.handSize + 2 ? 7.8 : 3
  }
  if (h.resetPoolForHandSize) return -5
  if (h.iceRezModifier && h.iceRezModifier.amount > 0 && cards[id].type === 'resource')
    return c.credits <= 8 && c.points < c.goal - 2 ? 7 : 3
  if (h.encounterStrengthLoss) return x.breakers.length ? 8.2 : 5.8
  if (h.breachOnScore) return c.points < c.goal - 2 ? 7.7 : 2
  if (h.searchInstalledCopy) return r.deck >= 4 && r.hand.some(t => t.id !== id &&
    spec(t)?.type === h.searchInstalledCopy && (v.decklist?.[t.id!] ?? 0) >= 2) ? 6 : 2
  if (h.resourceTrashTax) return x.runnerStyle().tags ? 7.8 : 3
  if (h.extraClickForEndTag) return x.runnerStyle().tags ? 7.8 : 2
  if (h.runWithoutPrograms) return v.servers.some(s => !s.ice.length && s.id !== 'archives') ? 7 : 3
  if (h.followUpBreakCost !== undefined) return x.breakers.some(t => counters(t, 'power')) ? 6.4 : 3
  if (h.blankOwnCard) return tools(x).some(t => cardHints[t.id!]?.coreEveryTurns) ? 6 : 2
  if (h.refundLostClick) return tools(x).some(t => cardHints[t.id!]?.clickLossPerTurn) ? 9 : 4
  if (h.replaceWithInstall) {
    const draw = h.replaceWithInstall.drawCorp
    // Normally install for free on the designated server. A forced
    // draw from empty R&D wins immediately even if the server is shut.
    return draw && c.deck < draw ? 50 : 0
  }
  if (h.firstProgramClick) return r.hand.some(t => spec(t)?.type === 'program') ? 7.5 : 4
  if (h.coreEveryTurns) return r.handSize <= 3 || r.deck < h.coreEveryTurns || r.tags ? -4 : 6.7
  if (h.tagForBadPub) return !c.badPub && x.runnerStyle().tags ? 6 : -3
  if (h.creditsOnIceRezForPrograms) return v.servers.some(s => s.ice.some(t => !t.rezzed)) &&
    r.hand.some(t => spec(t)?.type === 'program') ? 5.2 : 2
  if (h.clickForTagShield) return x.opponent?.tagPlan ? 6.2 : 1
  if (h.rdTop === 'look' && cards[id].type === 'resource') return c.deck && !x.rd?.[0] ? 5.7 : 2
  if (h.lossOnPurge) return tools(x).some(t => counters(t, 'virus') >= 2) ? 5.4 : 1
  if (h.firstHQMill || h.scoreMill) return x.runnerStyle().sabotage ? 7 : h.firstHQMill ? 5.6 : 3
  if (h.creditsPerAgendaPoint) return Math.min(8, 1.5 + h.creditsPerAgendaPoint * (r.goal - r.points))
  if (h.firstSuccessRevealHQ) return c.hand.length ? 5 : 2
  if (h.orderStack) return r.deck < 2 ? 0 : 3 + Math.min(h.orderStack, r.deck) / 2
  if (h.thinInstalledCopies) return r.deck >= 10 && x.breakers.length <= 2 ? 5 : 1
  if (h.taxEventsAndOperations) return x.runnerStyle().events || r.hand.filter(t => spec(t)?.type === 'event').length >= 2 ? 0 : 4
  if (h.protectInstalledRig) return x.breakers.length ? 5.5 : 2
  if (h.forfeitReward) return r.scored.some(t => cardHints[t.id!]?.forfeitFuelOnScore) ? 7 : 0
  if (h.forfeitFuelOnScore) return Object.keys(v.decklist ?? {}).some(id => cardHints[id]?.forfeitReward) ? 5.5 : 0
  if (h.trashExpose) return x.roots.some(t => !t.id && counters(t)) ? 6.2 : 2
}

export function supportAbility(x: Context, f: Face) {
  const h = cardHints[f.id!], { corp: c, runner: r } = x.v
  if (h?.forfeitReward) return r.credits < 14 && r.scored.some(t => cardHints[t.id!]?.forfeitFuelOnScore) ?
    plan(h.forfeitReward + 2, 'Fund the next install or run with fewer clicks.') : skip
  if (h?.trashExpose) return x.roots.some(t => !t.id && !t.seenId && counters(t)) ? plan(9, setup) : skip
  const effect = h?.replaceWithInstall
  if (!effect) return
  if (effect.drawCorp) return c.deck <= effect.drawCorp ? plan(50, setup) : skip
  if (effect.discardHQ) return c.hand.length >= effect.discardHQ ? plan(13, mill) : skip
  if (effect.breach === 'archives')
    return archivesDamage(x) <= r.hand.length &&
      (c.discard.some(isAgenda) || c.discard.filter(t => !t.id).length >= 4) ? plan(9, 'Check Archives.') : skip
}

export function supportChoice(x: Context, a: Action, f?: Face) {
  const { v } = x, r = v.runner, h = cardHints[v.focus?.id ?? '']
  const yes = (take: boolean) => plan(take === a.answer ? 12 : 0, setup)
  if (a.answer !== undefined) {
    if (h?.searchInstalledCopy) return yes(r.deck > 1)
    if (h?.extraClickForEndTag) return yes(x.runnerStyle().tags || !!r.tags && !x.opponent?.tagPlan)
    if (h?.clickForTagShield) return yes(!!x.opponent?.tagPlan && !x.runnerStyle().tags)
    if (h?.clickForRDLook) return yes(!!v.corp.deck && !x.rd?.[0] && (refunded(x) || r.clicks >= 3))
    if (h?.replaceWithInstall && v.run?.server === h.replaceWithInstall.server) {
      const site = x.server(v.run.server)!
      if (h.replaceWithInstall.drawCorp && v.corp.deck < h.replaceWithInstall.drawCorp) return yes(true)
      const access = cardHints[v.runSource?.id ?? '']?.access
      return yes(!pointsInReach(x, site) && !access?.cards && !(site.id === 'archives' && v.corp.discard.some(t => !t.id)))
    }
  }
  if (h?.blankOwnCard && a.kind === 'select' && f) {
    const hits = cardHints[f.id!]?.coreEveryTurns
    const dangerous = hits && counters(f, 'power') >= hits - 1
    return plan(dangerous ? 12 : f.uid === v.focus?.uid ? 5 : 0, setup)
  }
  if (h?.searchInstalledCopy && a.kind === 'select' && f) return plan(8, setup)
  if (a.pickPurpose === 'forfeit' && f && cardHints[f.id!]?.forfeitFuelOnScore) return plan(30, setup)
  if (h?.attachedStrength && f && x.breakers.includes(f))
    return plan(8 + boostValue(x, f, h.attachedStrength.amount), setup)
  if (a.pickPurpose === 'host' && f && cardHints[f.id!]?.attachedStrength?.hostsBreaker)
    return plan(10, setup)
  if (h?.orderStack && a.cardPick && a.id) {
    const id = a.id
    const value = has(r.hand, id) || has(v.rig, id) ? 0 :
      cards[id].subtypes.includes('icebreaker') ? breakerValue(x, id) : installValue(x, id)
    return plan(value, setup)
  }
  if (h?.thinInstalledCopies && typeof a.mode === 'number') {
    const last = v.events?.findLast(e => e.kind === 'install' && e.side === 'runner')
    const card = last?.kind === 'install' && last.id && cards[last.id]
    const redundant = card && (card.unique || card.subtypes.includes('console'))
    return plan(redundant && r.deck >= 8 ? a.mode : -a.mode, setup)
  }
}
