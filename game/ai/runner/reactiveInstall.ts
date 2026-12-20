import { cards } from '../../catalog.ts'
import { breakerRates, cardHints, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { type BreakPool, type Spend } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { baseIceStrength, breaksNeeded, classes, encounterInstallCost, iceStrength, iceTypes, removeIce } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { freshProgram } from './freshProgram.ts'
import { breaksLocked } from '../iceConditions.ts'
import { counters, fracterOnly, iceBlank, spec } from '../shared.ts'
import { limitedUses } from '../specialBreakers.ts'
import { coreCost } from './core.ts'
import { programFits, programPrice, spentIncome } from './programs.ts'

// Only removal during this encounter opens the route. Don't give a
// newly hosted virus a start-of-turn counter before the next turn.
export function removesNow(x: Context, id: string, ice: Face, site: Server, pool?: BreakPool) {
  const virus = cardHints[id]?.virus
  if (virus?.trashAtZero !== 'immediate' || !ice.id || (!iceBlank(ice) && icePreview[ice.id]?.cannotLower)) return
  const fresh = freshProgram({ id, uid: '' }, x.v)
  const hosted = [...(ice.hosted ?? []), fresh]
  const loss = counters(fresh, 'virus')
  const strength = loss ? baseIceStrength(x.v, ice, site) - loss : ice.strength
  return removeIce(x, { ...ice, hosted, strength }, site, 0, pool)
}

// An independent counter tool can be installed during this encounter.
// Keep only the activations left *after* getting through this layer.
export function freshBreaks(x: Context, tool: Face, ice: Face, site?: Server) {
  const rule = cardHints[tool.id!]?.discount
  if (rule?.kind !== 'break' || !rule.counter || rule.target || rule.gripPump || rule.afterBreak ||
      !ice.id || fracterOnly(ice) || breaksLocked(x, ice) ||
      rule.minStrength && iceStrength(x.v, ice, site) < rule.minStrength ||
      rule.subtype && !iceTypes(ice).includes(rule.subtype)) return
  const fresh = freshProgram(tool, x.v)
  const uses = Math.floor(counters(fresh, rule.counter) / (rule.cost ?? 1))
  const need = Math.ceil(breaksNeeded(ice, site, x.v) / rule.amount)
  if (need && uses >= need) return { uid: tool.uid, rule, strength: 0, uses: uses - need }
}

export type Install = { tool?: ReturnType<typeof freshBreaks>; cost: number; used?: Spend; source: Face; target: Face; removal: boolean }

// Keep the original seat projection intact. Inner layers can use a new
// breaker, but the installer and the fetched copy have both moved zones.
export function afterInstall(x: Context, { source, target, removal, tool }: Install): Context {
  const { v } = x, id = target.id!
  const fresh = freshProgram(target, v)
  if (tool) fresh.counters![tool.rule.counter!] = tool.uses * (tool.rule.cost ?? 1)
  const discard = v.runner.discard.filter(f => f.uid !== target.uid)
  discard.push({ id: source.id, uid: source.uid }, ...(source.hosted ?? []).filter(f => f.uid !== target.uid))
  const rig = v.rig.filter(f => f.uid !== source.uid)
  const needs = cards[id].memory ?? 0
  let memory = Math.max(0, (v.runner.memory ?? 0) - (spec(source).memory ?? 0)) + needs
  // programFits can free memory by retiring exhausted income programs.
  for (let i = rig.length - 1; i >= 0 && memory > (v.runner.maxMemory ?? 4); i--) {
    if (!spentIncome(rig[i]) || !spec(rig[i]).memory) continue
    memory -= spec(rig[i]).memory!
    discard.push(...rig.splice(i, 1))
  }
  if (removal) discard.push(fresh)
  else rig.push(fresh)
  const deck = v.runner.deck - Number(cardHints[source.id!]?.stackSearchCost !== undefined)
  if (removal) memory -= needs
  // Don't promise a second encounter on a spent charge, a different
  // host or a subtype chosen at installation.
  const reusable = !removal && classes[id] && limitedUses(v, fresh) === undefined &&
    breakerRates[id]?.target !== 'host' && !cardHints[id]?.declaredIceTypes
  return { ...x, breakers: reusable ? [...x.breakers, fresh] : x.breakers,
    v: { ...v, rig, runner: { ...v.runner, discard, memory, deck } } }
}

// Sources trashed to pay for a program. Include the cost of using
// that program and reserve any weakening counters for this layer.
export function reactiveInstall(x: Context, source: Face, ice: Face, site: Server, pool?: BreakPool) {
  const { v } = x, h = cardHints[source.id!]
  if (!x.opponent?.list || v.side !== 'runner' || source.suppressed || source.facedown ||
      pool?.usedCrew?.includes(source.uid) || !h) return
  const search = h.stackSearchCost
  let candidates: Face[]
  if (h.installHeapProgram) candidates = v.runner.discard
  else if (h.installHostedDiscount !== undefined) candidates = source.hosted ?? []
  else if (search !== undefined && v.decklist) {
    // Count copies outside the stack, including earlier searches on
    // this route. Their order and physical IDs aren't part of the quote.
    if (!v.runner.deck) return
    const left = remainingDeck(v)
    if (!left) return
    candidates = Object.keys(left).filter(id => left[id] && cards[id]?.type === 'program')
      .map(id => ({ uid: '?' + id + left[id], id }))
  } else return
  const freed = spec(source).memory ?? 0
  let best: Install | undefined
  for (const t of candidates) {
    const id = t.id
    if (!id || cards[id].type !== 'program' || coreCost(id) || pool?.usedCrew?.includes(t.uid) ||
        !programFits(v, id, freed)) continue
    const setup = Math.max(0, programPrice(v, id) - (h.installHostedDiscount ?? 0)) + (search ?? 0)
    const removal = removesNow(x, id, ice, site, pool)
    const tool = !classes[id] ? freshBreaks(x, t, ice, site) : undefined
    if (!removal && !classes[id] && !tool && !(search !== undefined && (id === 'chromatophores' || id === 'botulus'))) continue
    const cost = removal || tool ? setup : encounterInstallCost(x, id, ice, site, setup)
    if (cost < (best?.cost ?? Infinity))
      best = { cost, tool, source, target: t, used: removal?.used, removal: !!removal }
  }
  return best
}
