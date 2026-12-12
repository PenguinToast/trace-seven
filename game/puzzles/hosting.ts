import { cards, type Card } from '../catalog.ts'
import type { HostingRule } from '../engine/hostingData.ts'
import { hosting } from '../registry.ts'
import { hostedCards, idOf, puzzleInstallLimit, type Slot } from './types.ts'

export function isTrojan(card: Card) {
  return hosting.ice.cards.includes(card.id)
}

export function canHostTrojan(slot: Slot) {
  const { id, rezzed = true } = typeof slot === 'string' ? { id: slot } : slot
  return cards[id]?.type === 'ice' && (!rezzed || !hosting.noHost.includes(id))
}

export function hostRule(slot: Slot): HostingRule | undefined {
  return canHostTrojan(slot) ? hosting.ice : hosting.hosts[idOf(slot)]
}

export function hostHasRoom(host: Slot, rule = hostRule(host)) {
  return !!rule && hostedCards(host).length < (rule.limit ?? puzzleInstallLimit)
}

export function accepts(host: Slot, card: Card) {
  const rule = hostRule(host)
  if (!rule || card.side !== rule.side || card.type === 'identity' || !hostHasRoom(host, rule)) return false
  if (rule.distinct && hostedCards(host).some(c => idOf(c) === card.id)) return false
  return !rule.cards || rule.cards.includes(card.id)
}
