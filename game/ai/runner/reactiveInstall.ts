import { cards } from '../../catalog.ts'
import { breakerRates, cardHints, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { type BreakPool, type Spend } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { classes, encounterInstallCost, removeIce } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { iceBlank, spec } from '../shared.ts'
import { limitedUses } from '../specialBreakers.ts'
import { coreCost } from './core.ts'
import { programFits, programPrice, spentIncome } from './programs.ts'

// Only removal during this encounter opens the route. Don't give a
// newly hosted virus a start-of-turn counter before the next turn.
export function removesNow(x: Context, id: string, ice: Face, site: Server, pool?: BreakPool) {
  const virus = cardHints[id]?.virus
  if (virus?.trashAtZero !== 'immediate' || !ice.id || (!iceBlank(ice) && icePreview[ice.id]?.cannotLower)) return
  const hosted = [...(ice.hosted ?? []), { id, uid: '' }]
  return removeIce(x, { ...ice, hosted }, site, 0, pool)
}

export type Install = { cost: number; used?: Spend; source: Face; target: Face; removal: boolean }

// Keep the original seat projection intact. Inner layers can use a new
// breaker, but the installer and the fetched copy have both moved zones.
export function afterInstall(x: Context, { source, target, removal }: Install): Context {
  const { v } = x, id = target.id!
  const fresh = { id, uid: target.uid, installedThisTurn: true }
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
    if (!removal && !classes[id] && !(search !== undefined && (id === 'chromatophores' || id === 'botulus'))) continue
    const cost = removal ? setup : encounterInstallCost(x, id, ice, site, setup)
    if (cost < (best?.cost ?? Infinity))
      best = { cost, source, target: t, used: removal?.used, removal: !!removal }
  }
  return best
}
