/** Public card pools only. A Corp has no access to the Runner's pinned
 * card, chosen signature, spare six or private scouting report. */
import type { Face, View } from '../../types.ts'
import { deckCopies } from '../../catalog.ts'
import { sparringPool } from '../../lists.ts'
import { heistEdition, planHeist, runnerIds, signatures } from '../../heist/model.ts'
import { equipmentFor, kitCards, presets, runnerFor, validGear, type Loadout } from '../../heist/kits.ts'
import { factionOf, mastery, teams } from '../../heist/roster.ts'
import { heistCardIds } from '../../heist/physical.ts'

export function sparLists(v: View, side: 'runner' | 'corp') {
  const identity = v[side].identity.id
  return ['faction', 'advanced'].flatMap(family => {
    const pool = sparringPool(family)
    return Object.keys(pool).sort().map(key => pool[key])
      .filter(d => d.side === side && d.identity === identity).map(d => d.cards)
  })
}

// Only Headquarters starts with free equipment. Use the public finale pool
// without asking for the player’s private loadout or reports.
const equipmentTemplate = { ...planHeist('docklands_pass', 1, 2), job: 'hq' as const, stage: 4 as const }

export function visibleGear(v: View) {
  const runner = runnerIds.find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  if (!runner) return
  const kit = { ...equipmentTemplate, runner }
  const allowed = equipmentFor(kit)
  const gear = v.rig.flatMap(f => f.id && allowed.includes(f.id) ? [f.id] : [])
  return validGear(gear, kit) ? gear : undefined
}

const cache = new Map<string, Record<string, number>[]>()
export function runnerLists(v: View, gear?: string[]) {
  if (!v.heist) return sparLists(v, 'runner')
  const runner = runnerIds.find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  if (!runner || !gear || !validGear(gear, { ...equipmentTemplate, runner })) return []
  const edition = v.heist.edition === 15 ? 15 : heistEdition
  const key = [edition, runner, ...gear].join('/')
  const saved = cache.get(key)
  if (saved) return saved
  const lists: Record<string, number>[] = []
  const starts = edition === 15 ? signatures : [...signatures, ...teams[factionOf(runner)].map(r => mastery[r])]
  for (const signature of starts) {
    const other = signatures.filter(s => s !== signature)
    const loot: string[][] = [[]]
    // Order does not change the final list. Enumerate each loot set once.
    for (const card of other) {
      const extensions = loot.filter(items => items.length < (edition === 15 ? 2 : 3))
      loot.push(...extensions.map(items => [...items, card]))
    }
    for (const items of loot) {
      const kit: Loadout = { edition, job: 'hq', runner, gear, signature, loot: items }
      const { signature: base, faction, protection, denial, pressure } = presets(kit)
      for (const sideboard of [base, faction, protection, denial, pressure]) lists.push(kitCards({ ...kit, sideboard }))
    }
  }
  cache.set(key, lists)
  return lists
}

// Only enumerate against observed cards and the total size of the hidden
// zones. Inconsistent or custom decks fall back to the regular pilot.
export function runnerPools(lists: Record<string, number>[], visible: Face[], hidden: number) {
  const known: Record<string, number> = {}
  for (const f of visible) if (f.id && !heistCardIds.has(f.id)) known[f.id] = (known[f.id] ?? 0) + 1
  const need = Object.entries(known)
  return lists.filter(deck => need.every(([id, n]) => (deck[id] ?? 0) >= n)).flatMap(deck => {
    const pool = deckCopies(deck, known)
    return pool.length === hidden ? [pool] : []
  })
}
