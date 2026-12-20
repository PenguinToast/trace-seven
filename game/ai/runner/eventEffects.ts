import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, iceTypes, price } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, has, isAgenda, plan, type Plan, remote, skip, spec, strength } from '../shared.ts'
import { breakerValue, installValue } from './cards.ts'
import { gripValue, installedValue } from './choices.ts'
import { availableDraws } from './grinder.ts'
import { bestRun, run } from './runs.ts'
import { runClicks } from './targets.ts'
import { programFits } from './programs.ts'

const economy = 'Fund the next install or run with fewer clicks.'
const search = 'Prefer useful tools and breakers for the ice already on the table.'
const draw = 'Draw into new options and buffer against damage.'
const use = 'Use the optional effect this card offers.'

function heldValue(x: Context, id: string, uid?: string) {
  const { v } = x
  const duplicate = v.rig.some(t => t.id === id && !t.facedown) || v.runner.hand.some(t =>
    t.id === id && t.uid !== uid && !v.pickProgress?.picked.includes(t.uid))
  if (cardHints[id]?.refill?.credits) return 7
  return gripValue(x, id, duplicate)
}

// Charge little for a spent tool. Never sacrifice a working breaker
// just because no ice of its class happens to be rezzed yet.
function sacrifice(x: Context, f: Face) {
  if (f.hosted?.length) return 10
  if (f.facedown || !f.id || f.counters?.power === 0 && classes[f.id]) return 0
  if (x.v.rig.some(t => t.id === f.id && t.uid !== f.uid && !t.facedown &&
      !x.v.pickProgress?.picked.includes(t.uid))) return 1
  return Math.max(installedValue(x, { card: f.uid }, f.id), installValue(x, f.id))
}

// A public effect may have put a non-agenda in the score area for
// zero or even negative points. Don't infer its value from its type.
function freeForfeit(x: Context, f: Face) {
  return !isAgenda(f) && x.v.events?.some(e =>
    e.kind === 'addToScore' && e.side === 'runner' && e.uid === f.uid && e.points <= 0)
}

// Price the follow-up with the actual ice and the subtypes granted for
// this turn. Don't spend a click on an already affordable route.
function alteredIce(x: Context, design: string, before: boolean, uid?: string): Plan {
  const { v } = x, r = v.runner, types = cardHints[design]!.addIceTypes!
  if (r.clicks <= Number(before) || !x.breakers.length) return skip
  const hand = [...r.hand], payment = hand.findIndex(t => t.id === design)
  if (before && payment >= 0) hand.splice(payment, 1)
  const runner = { ...r, hand, clicks: r.clicks - Number(before), credits: r.credits - (before ? cards[design].cost ?? 0 : 0) }
  const next = { ...x, v: { ...v, runner, phase: 'action' as const } }
  let best: Plan = skip
  for (const s of v.servers) for (const ice of s.ice) {
    if (!ice.rezzed || uid && ice.uid !== uid || price(x, ice, s) <= runner.credits) continue
    const target = { ...ice, iceTypes: [...new Set([...iceTypes(ice), ...types])] }
    if (price(next, target, s) > runner.credits) continue
    const line = run(next, { ...s, ice: s.ice.map(f => f === ice ? target : f) })
    if (line.score - 1 > best.score) best = { ...line, score: line.score - 1 }
  }
  return best
}

// The search plays an event directly from the stack. It takes no
// additional click and consumes no second grip card. Check restrictions
// at the actual search menu before committing.
function fetchedRun(x: Context, design: string, id: string, before: boolean): Plan {
  const { v } = x, r = v.runner, card = cards[id]
  const credits = r.credits - (before ? cards[design].cost ?? 0 : 0)
  if (!card?.subtypes.includes('run') || card.subtypes.includes('priority') ||
      credits < (card.cost ?? 0) || before && cardHints[id]?.conditionalPlay) return skip
  const hand = [...r.hand], i = hand.findIndex(t => t.id === design)
  if (before && i >= 0) hand.splice(i, 1)
  hand.push({ id, uid: '' })
  const clicks = r.clicks - (before ? 2 : 0) + (card.subtypes.includes('double') ? 2 : 1)
  const next = { ...x, v: { ...v, phase: 'action' as const, runner: { ...r, hand, clicks, credits } } }
  return bestRun(next, id, before ? v.actions.flatMap(a => a.kind === 'run' && a.server ? [a.server] : []) : undefined)
}

// Replacing the R&D breach forfeits the current access and adds a tag.
// Reserve a click and credits to clear it, and recheck when offered.
function taggedInstall(x: Context, via: string, target?: string) {
  const r = x.v.runner, rd = x.server('rd')
  if (!r.deck || !rd || runClicks(x.v, via) < 1 || x.rd?.[0] && cards[x.rd[0]].type === 'agenda') return 0
  const discount = cardHints[via]!.taggedProgramDiscountPerIce! * rd.ice.length
  const remaining = target ? undefined : remainingDeck(x.v) ?? x.v.decklist
  const pool = target ? [target] : Object.keys(remaining ?? {}).filter(id => remaining![id] > 0)
  let best = 0
  for (const id of pool) {
    const card = cards[id]
    if (card.type !== 'program' || has(x.v.rig, id) || !programFits(x.v, id) ||
        r.credits < 2 + Math.max(0, (card.cost ?? 0) - discount)) continue
    const value = classes[id] ? breakerValue(x, id) : installValue(x, id)
    if (value >= 5.8) best = Math.max(best, value + Math.min(discount, card.cost ?? 0))
  }
  return best
}

export function eventValue(x: Context, id: string): Plan | undefined {
  const h = cardHints[id], { v } = x, r = v.runner
  if (!h) return
  if (h.runnerCurrent) {
    if (r.other.some(t => t.otherZone === 'resolving' && spec(t)?.subtypes.includes('current'))) return skip
    switch (h.runnerCurrent) {
      case 'blankIdentity': return v.corp.identity.suppressed ? skip : plan(7.2, use)
      case 'handPerBadPub': return v.corp.badPub ? plan(6 + v.corp.badPub, use) : skip
      case 'taxRepeatScore': return v.corp.scored.some(t => t.id &&
        (x.opponent?.list?.[t.id] ?? 3) > v.corp.scored.filter(other => other.id === t.id).length) ? plan(7, use) : skip
      case 'weakenFirstIce': return plan(x.breakers.length ? 7 : 3, use)
      case 'limitIce': return plan(v.servers.filter(s => s.ice.length).length < 2 ? 6 : 2, use)
      case 'taxNonIce': return plan(x.roots.some(t => !t.rezzed) ? 7 : 5, use)
      case 'taxDraw': return plan(v.corp.hand.length <= 3 ? 7 : 5, use)
    }
  }
  if (h.removeIce) {
    const mode = h.removeIce
    return v.servers.some(s => s.ice.some(t => mode === 'corpChoice' || !!t.rezzed === (mode === 'derez')))
      ? plan(mode === 'corpChoice' ? 9 : 7.2, use) : skip
  }
  if (h.drawToLimit) return Math.min(r.deck, availableDraws(x), r.handSize + 1 - r.hand.length) >= 3 ? plan(7, draw) : skip
  if (h.returnAfterTagRemoval) return r.tags ? plan(18, 'Clear tags before the Corp can use them.') : skip
  if (h.addVirus) return plan(4 + h.addVirus, use)
  if (h.preventDamageOrBadPub) return plan((r.hand.length <= 3 ? 6 : 3) + h.preventDamageOrBadPub, use)
  if (h.forfeitForBadPub) return r.scored.some(f => freeForfeit(x, f)) ? plan(8, use) : skip
  // A parity wager has zero expected gain against an unbiased guess.
  // Don't pay a card and click for it as ordinary income.
  if (h.parityWager) return skip
  if (h.revealHQ) return v.corp.hand.length > 1 && r.clicks > 2 ? plan(5.4, use) : skip
  if (h.exposeTrashRemote) return v.servers.some(s => remote(s) && s.root.some(f => !f.rezzed && !isAgenda(f)))
    ? plan(6.5, use) : skip
  if (h.swapInstalled) {
    const spent = v.rig.some(t => spec(t)?.type === h.swapInstalled && sacrifice(x, t) <= 2)
    return spent && (h.swapInstalled === 'program' || r.deck) ? plan(6.5, search) : skip
  }
  if (h.gripInstall) {
    const { types, discount, count } = h.gripInstall
    const bank = r.credits - (cards[id].cost ?? 0)
    const costs = r.hand.filter(t => t.id && types.includes(spec(t).type) &&
      !has(v.rig, t.id) && (count > 1 || (spec(t).cost ?? 0) >= 2))
      .map(t => Math.max(0, (spec(t).cost ?? 0) - discount)).sort((a, b) => a - b)
    const efficient = count > 1 ? costs[0] + costs[1] <= bank : costs[0] <= bank
    return efficient ? plan(8.4, discount ? 'Install a tool at a discount.' : search) : skip
  }
  if (h.topInstall) {
    const { look, type, discount } = h.topInstall
    const pool = remainingDeck(v) ?? v.decklist
    if (!r.deck || !pool) return skip
    let total = 0, useful = 0
    for (const [key, n] of Object.entries(pool)) {
      total += n
      const q = cards[key]
      if ((type ? q.type === type : q.type !== 'event') && !has(v.rig, key) &&
          (q.cost ?? 0) >= 3 && (q.cost ?? 0) <= discount + r.credits - (cards[id].cost ?? 0)) useful += n
    }
    // Approximate a random stack prefix from our own remaining counts.
    const chance = 1 - (1 - useful / Math.max(1, total)) ** Math.min(look, r.deck)
    return plan(8 * chance, search)
  }
  if (h.exposeCount) {
    const unknown = v.servers.flatMap(s => [...s.root, ...s.ice]).filter(f => !f.id && !f.seenId)
    if (!unknown.length) return skip
    const priority = r.clicks > 1 && unknown.some(t => counters(t) && x.roots.includes(t))
    return plan((priority ? 6 : 2.5) + Math.min(h.exposeCount, unknown.length), search)
  }
  if (h.drawBoth) return v.corp.deck <= h.drawBoth ? plan(45, draw) :
    Math.min(r.deck, availableDraws(x)) >= h.drawBoth && r.hand.length <= r.handSize - 1 ? plan(5.8, draw) : skip
  if (h.setCredits) return h.setCredits > r.credits + 1 ? plan(8, economy) : skip
  if (h.sellGripPrograms) {
    const spare = r.hand.filter(f => f.id && spec(f).type === 'program' && heldValue(x, f.id, f.uid) < 5)
    const cash = (h.refill?.credits ?? 0) + Math.min(h.sellGripPrograms.max, spare.length) * h.sellGripPrograms.credits
    return cash > 0 ? plan(cash >= 4 ? 9 : 5.8, economy) : skip
  }
  if (h.drainCorp) return plan(v.corp.credits ? 9 : 6, economy)
  if (h.virusTarget === 'corp' && h.refill?.credits) return plan(8.2, economy)
  if (h.createEvents) {
    const target = h.createEvents.id
    if (has(r.hand, target)) return skip
    const useful = cardHints[target]?.refill?.credits || cards[target].subtypes.includes('run') ||
      cardHints[target]?.addIceTypes && x.breakers.length
    return plan(useful && r.hand.length < r.handSize + r.clicks - 1 ? 7.7 : 1, draw)
  }
  if (h.chargeOnCentralSuccess || h.drainOnAdvance)
    return r.other.some(t => t.otherZone === 'resolving' && spec(t)?.subtypes.includes('current'))
      ? skip : plan(6.2, economy)
  if (h.selectFromStack) {
    if (!r.deck) return skip
    const picker = h.selectFromStack
    if (picker.cost && r.credits < picker.cost && !Object.keys(remainingDeck(v) ?? v.decklist ?? {})
        .some(key => cards[key].subtypes.includes(picker.freeSubtype ?? ''))) return skip
    return plan(r.hand.length <= r.handSize && Math.min(r.deck, picker.take) >= 2 ? 7.6 : 3, search)
  }
  if (h.cycleGrip) return r.deck >= 2 && availableDraws(x) >= 2 &&
    r.hand.some(f => f.id && f.id !== id && heldValue(x, f.id, f.uid) < 5) ? plan(6.6, draw) : skip
  if (h.drawBySacrifice) {
    const n = Math.min(h.drawBySacrifice.draw, r.deck, availableDraws(x))
    const spare = v.rig.filter(f => sacrifice(x, f) <= 3)
    return n > h.drawBySacrifice.cards && spare.length >= h.drawBySacrifice.cards &&
      r.hand.length < r.handSize ? plan(7.5, draw) : skip
  }
  if (h.returnInstalled) return v.rig.some(f => f.id && classes[f.id] && f.counters?.power === 0)
    ? plan(6.5, search) : skip
  if (h.addIceTypes) return alteredIce(x, id, true)
  if (h.stackBreakerSubtype || h.playStackRun) {
    if (!r.deck) return skip
    const remaining = remainingDeck(v) ?? v.decklist
    if (!remaining) return plan(4, search)
    let best: Plan = skip
    for (const target in remaining) {
      if (!remaining[target]) continue
      if (h.stackBreakerSubtype && classes[target] && cards[target].subtypes.includes(h.stackBreakerSubtype) &&
          !has(v.rig, target) && r.credits >= (cards[id].cost ?? 0) + (cards[target].cost ?? 0)) {
        const value = breakerValue(x, target)
        if (value > best.score) best = plan(value + 0.5, search)
      } else if (h.playStackRun) {
        const attack = fetchedRun(x, id, target, true)
        if (attack.score - 1 > best.score) best = { ...attack, score: attack.score - 1 }
      }
    }
    return best
  }
}

export function eventChoice(x: Context, a: Action, design: string, id: string, f?: Face) {
  const h = cardHints[design], { v } = x, r = v.runner
  if (h?.forfeitForBadPub && f && a.pickPurpose === 'forfeit' && freeForfeit(x, f)) return plan(25, use)
  if (h?.parityWager && a.amountOffer) return plan(-a.amountOffer.value, economy)
  if (typeof a.mode === 'number' && (h ?? cardHints[x.m.variableCost!])?.increaseRunRez === 'bidFirst') {
    // Deny the first rez when the tax alone exceeds the public bank.
    // Keep enough credits for further ice and the breach.
    const needed = v.corp.credits + 1
    return plan(a.mode === (r.credits >= needed + 4 ? needed : 0) ? 10 : 0, use)
  }
  if (h?.trashIceOnRun === 'sacrificeStrength') {
    if (a.kind === 'select' && f) return plan(12 - sacrifice(x, f), use)
    if (a.answer !== undefined) {
      const ice = x.face(v.run?.ice)
      const safe = !!ice && !cardHints[ice.id!]?.untrashable &&
        v.rig.filter(t => sacrifice(x, t) <= 2).length >= strength(ice)
      return plan(a.answer === safe ? 10 : 0, use)
    }
  }
  if (h?.returnAfterTagRemoval && a.answer !== undefined)
    return plan(a.answer === (!!r.tags && r.credits >= h.returnAfterTagRemoval) ? 10 : 0, use)
  if (h?.firstEncounterEscape && a.answer !== undefined) {
    const ice = x.face(v.run?.ice)
    if (ice) return plan(a.answer === (price(x, ice, x.server(v.run?.server)) > r.credits + (v.run?.credits ?? 0)) ? 10 : 0, use)
  }
  if (h?.removeIce === 'corpChoice' && a.pickPurpose === 'targetServer') {
    const s = typeof a.mode === 'string' ? x.server(a.mode) : v.servers[v.actions.indexOf(a)]
    if (!s?.ice.length) return skip
    const cheapest = Math.min(...s.ice.map(ice => ice.rezzed ? price(x, ice, s) : 2))
    return plan((s.root.some(isAgenda) ? 12 : s.id === 'rd' || s.id === 'hq' ? 6 : 2) + Math.min(5, cheapest), use)
  }
  if (h?.replaceBreach === 'clicksForHQTrash' && a.kind === 'choice') {
    const spend = Math.min(v.corp.hand.length, r.clicks - 1)
    const take = spend >= 2 && !x.opponent?.held?.some(t => cards[t].type === 'agenda')
    return plan((take ? a.amountOffer?.value === spend : !a.amountOffer) ? 10 : 0, use)
  }
  if (h?.taggedProgramDiscountPerIce) {
    if (a.answer !== undefined) return plan(a.answer === (taggedInstall(x, design) >= 8) ? 10 : 0, search)
    if (a.kind === 'select' && cards[id]?.type === 'program') return plan(taggedInstall(x, design, id), search)
  }
  if (!h || a.kind !== 'select') return
  if (h.addVirus && f) return plan(4 + (cardHints[id]?.virus?.cashPerCounter ?? 0) * h.addVirus +
    (cardHints[id]?.access ? 4 : 0), use)
  if (h.swapInstalled && f && v.rig.includes(f)) return plan(12 - sacrifice(x, f), search)
  if (h.exposeTrashRemote && f) return plan(f.rezzed || isAgenda(f) ? 0 : 3 + counters(f), use)
  if (h.addIceTypes && a.card) return alteredIce(x, design, false, a.card)
  if (h.drawBySacrifice && f) return plan(12 - sacrifice(x, f), draw)
  if (!id || !cards[id]) return
  if (h.returnInstalled && f) return classes[id] && f.counters?.power === 0 ? plan(9, search) : skip
  if (h.playStackRun) return fetchedRun(x, design, id, false)
  if (h.cycleGrip || h.sellGripPrograms) {
    const picked = v.pickProgress?.picked.length ?? 0
    if (h.cycleGrip && picked >= Math.min(r.deck, availableDraws(x))) return skip
    const value = heldValue(x, id, a.card)
    return value < 5 ? plan(10 - value, h.cycleGrip ? draw : economy) : skip
  }
  if (h.selectFromStack) {
    const duplicate = v.pickProgress?.picked.some(uid => x.face(uid)?.id === id)
    const value = duplicate ? 0 : heldValue(x, id)
    if (h.selectFromStack.cost && (value <= 1 || value < 6 && (r.credits < 4 || r.hand.length >= r.handSize) ||
        r.hand.length >= r.handSize + r.clicks && value < 9)) return skip
    return plan(1 + value, search)
  }
}

export function runEventBonus(x: Context, s: Server, via: string, extra: number) {
  const { v } = x, h = cardHints[via], r = v.runner
  let bonus = 0
  if (r.other.some(t => t.otherZone === 'resolving' && cardHints[t.id!]?.stealBonus) &&
      (s.id === 'hq' || s.id === 'rd' || s.root.some(f => spec(f)?.type === 'agenda'))) bonus += 1.2
  if (!remote(s) && !['rd', 'hq', 'archives'].some(t => x.m.reached?.[t])) {
    const current = r.other.find(t => t.otherZone === 'resolving' && cardHints[t.id!]?.chargeOnCentralSuccess)
    if (current) bonus += counters(current, 'credit') + 1
  }
  if (!h) return bonus
  if (h.trashFullyBroken) bonus += s.ice.some(t => t.rezzed && iceTypes(t).includes(h.trashFullyBroken!) &&
    !cardHints[t.id!]?.untrashable && price(x, t, s) <= r.credits) ? 4 : -1
  if (h.trashIceOnRun === 'archivesCopy') bonus += v.servers.some(server => server.ice.some(t =>
    t.rezzed && has(v.corp.discard, t.id!))) ? 5 : -1
  if (h.trashIceOnRun === 'sacrificeStrength') {
    const spare = v.rig.filter(f => sacrifice(x, f) <= 2).length
    bonus += s.ice.some(t => t.rezzed && strength(t) <= spare) ? 3 : -1
  }
  if (h.increaseRunRez || h.firstEncounterEscape) bonus += s.ice.some(t => !t.rezzed) ? 1.5 : -3
  if (h.replaceBreach === 'clicksForHQTrash') bonus += runClicks(v, via) >= 3 && v.corp.hand.length >= 2 ? 3 : -1
  if (h.freeAccessTrash) bonus += h.freeAccessTrash === 'each' ? 2 + Math.min(2, extra) : 2.5
  if (h.breakerBankOnSuccess) bonus += h.breakerBankOnSuccess * 0.8
  if (h.taggedProgramDiscountPerIce && taggedInstall(x, via) >= 8) bonus += 3
  if (h.runIncome?.perAccess) bonus += h.runIncome.perAccess * (1 + extra)
  if (h.drawBeforeRun) bonus += Math.min(r.deck, availableDraws(x), h.drawBeforeRun)
  if (h.runsInSequence && v.phase === 'action')
    bonus += Math.min(3, h.runsInSequence - 1) - (r.clicks - 1) * 3
  const install = h.runInstall
  if (install) {
    const pool = install.from === 'stack' ? remainingDeck(v) ?? v.decklist : undefined
    const ids = install.from === 'grip' ? r.hand.flatMap(f => f.id ?? []) :
      r.deck && pool ? Object.keys(pool).filter(k => pool[k]) : []
    const discount = install.discount === 'accesses' ? 1 + extra : install.discount
    const viable = ids.filter(id => install.types.includes(cards[id].type) && !has(v.rig, id) &&
      (cards[id].cost ?? 0) <= r.credits + discount && installValue(x, id) >= 4)
    bonus += Math.min(install.count, viable.length) * (2 + Math.min(discount, 2))
  }
  return bonus
}
