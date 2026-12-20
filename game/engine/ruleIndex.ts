import { cards, type Card } from '../catalog.ts'
import { registry, type Effect, type Subroutine } from './api.ts'

type SubroutineRef = readonly [source: string, instruction: number | string]
const named: [Subroutine, SubroutineRef][] = []

// Variable and granted arrows have names instead of printed ordinals.
export function namedSub(ref: readonly [string, string], sub: Subroutine) {
  named.push([sub, ref])
  return sub
}

// Only the pack assembler builds these indexes. An early import of a
// save codec must never take a snapshot of a partly populated registry.
// Reading these never examines a player's deck or any unrevealed card.
function indexDefinitions() {
  // Resolve interruptions from the installed declaration even if the
  // function that starts a new occurrence is subsequently replaced.
  const subroutines = new Map<Subroutine, { ref: SubroutineRef; during: Effect['during'] }>()
  const byRef = new Map<string, Subroutine>()
  function register(sub: Subroutine, ref: SubroutineRef) {
    const key = JSON.stringify(ref)
    if (byRef.has(key) || subroutines.has(sub)) throw Error('Duplicate subroutine: ' + key)
    subroutines.set(sub, { ref, during: sub.effect.during })
    byRef.set(key, sub)
  }

  // Each printed arrow has one declaration. Encounter rows hold the
  // separate broken/fired status of every occurrence of that declaration.
  const printed = new WeakMap<Effect[], Subroutine[]>()
  function printedRows(card: Card, effects: Effect[]) {
    if (!effects.length) return []
    const known = printed.get(effects)
    if (known) return known
    const arrow = '[subroutine]'
    const labels = card.text.split('\n').filter(line => line.startsWith(arrow))
    const rows = effects.map((effect, i) => ({
      label: labels[i]?.slice(arrow.length).trim() ?? 'Subroutine ' + (i + 1), effect,
    }))
    printed.set(effects, rows)
    return rows
  }
  for (const [sub, ref] of named) register(sub, ref)
  for (const [id, rule] of Object.entries(registry)) {
    if (Array.isArray(rule.subs)) printedRows(cards[id], rule.subs).forEach((sub, i) => register(sub, [id, i + 1]))
    if (rule.replacementSub) register(rule.replacementSub, [id, 'replacement'])
  }

  // A copied instruction retains its effect and stable reference across
  // saves but is a gained, not printed, subroutine on the receiving ice.
  const copies = new WeakMap<Subroutine, Subroutine>()
  for (const [original, { ref }] of [...subroutines]) {
    const copy: Subroutine = { ...original, native: false, origin: 'before' }
    register(copy, [ref[0], 'copy-' + ref[1]])
    copies.set(original, copy)
    copies.set(copy, copy)
  }

  // Index possible defenses by window, independently of what is installed.
  const defenses = Object.entries(registry).flatMap(([id, d]) =>
    d.rezBluff ? [{ card: cards[id], ...d.rezBluff }] : [])
  const rezBluffs = {
    beforeApproach: defenses.filter(d => d.beforeApproach).map(d => d.card),
    beforeSteal: defenses.filter(d => d.beforeSteal).map(d => d.card),
    purge: defenses.filter(d => d.purge).map(d => d.card),
    atIce: defenses.flatMap(d => d.atIce ? [{ card: d.card, ...d.atIce }] : []),
    afterDiscard: defenses.flatMap(d => d.afterDiscard ? [{ card: d.card, useful: d.afterDiscard }] : []),
  }
  const inactiveEvents = (['hand', 'installed', 'deck'] as const).map(zone => ({
    zone, events: new Set(Object.values(registry).flatMap(d => d.inactiveTriggers?.[zone] ?? [])),
  }))
  const discardEvents = new Set(Object.values(registry).flatMap(d => d.discardTriggers ?? []))
  const damageOperations = Object.entries(registry).flatMap(([id, d]) =>
    d.damageThreat ? [{ ...d.damageThreat, id, cost: cards[id].cost! }] : [])
  const subroutine = (ref: unknown) => byRef.get(JSON.stringify(ref))
  const breachEffects = Object.values(registry).flatMap(d => d.settleBreach ? [d.settleBreach] : [])
  return { rezBluffs, breachEffects, discardEvents, inactiveEvents, damageOperations, subroutines, subroutine, printedRows, copies }
}

let index: ReturnType<typeof indexDefinitions> | undefined
export function installRules() {
  if (index) throw Error('Rules already installed')
  return index = indexDefinitions()
}

export function ruleIndex() {
  if (!index) throw Error('Rules have not been installed')
  return index
}
