import { cards } from '../catalog.ts'
import { registry } from './api.ts'

// Build public indexes once, after the application has installed its packs.
// Reading these never examines a player's deck or any unrevealed card.
function indexDefinitions() {
  // Index possible defenses by window, independently of what is installed.
  const defenses = Object.entries(registry).flatMap(([id, d]) =>
    d.rezBluff ? [{ card: cards[id], ...d.rezBluff }] : [])
  const rezBluffs = {
    beforeApproach: defenses.filter(d => d.beforeApproach).map(d => d.card),
    beforeSteal: defenses.filter(d => d.beforeSteal).map(d => d.card),
    purge: defenses.filter(d => d.purge).map(d => d.card),
    atIce: defenses.flatMap(d => d.atIce ? [{ card: d.card, ...d.atIce }] : []),
    afterDiscard: defenses.flatMap(d => d.afterDiscard ?? []),
  }
  const discardEvents = new Set(Object.values(registry).flatMap(d => d.discardTriggers ?? []))
  const damageOperations = Object.entries(registry).flatMap(([id, d]) =>
    d.damageThreat ? [{ ...d.damageThreat, cost: cards[id].cost! }] : [])
  return { rezBluffs, discardEvents, damageOperations }
}

let index: ReturnType<typeof indexDefinitions> | undefined
export const ruleIndex = () => index ??= indexDefinitions()
