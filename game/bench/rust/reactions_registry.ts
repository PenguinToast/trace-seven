/** Run `bun bench/rust/reactions_registry.ts` from game/ after changing reaction declarations. */
import { writeFileSync } from 'node:fs'
import { cards } from '../../catalog.ts'
import { registry } from '../../registry.ts'

// Invert the printed definitions once. Neither conditions nor effects are
// executed here. The referee still checks active sources and live conditions.
export function reactionRegistry() {
  // Use the same vocabulary as the policy, including banned prints and
  // excluding the scenario-only definitions also registered by the engine.
  const ids = Object.keys(cards).sort()
  for (const id of ids) {
    if (!Object.hasOwn(registry, id)) throw Error('Missing card definition: ' + id)
  }
  function byEvent(field: 'on' | 'when'): Record<string, string[]> {
    const groups = new Map<string, string[]>()
    for (const id of ids) {
      for (const [event, callback] of Object.entries(registry[id][field] ?? {})) {
        if (typeof callback !== 'function') throw Error(`Invalid ${id}.${field}.${event}`)
        const group = groups.get(event)
        if (group) group.push(id)
        else groups.set(event, [id])
      }
    }
    return Object.fromEntries([...groups.keys()].sort().map(event => [event, groups.get(event)!]))
  }
  // Match engine/reactions.ts eventSources. A card may persist for one
  // occurrence but not another. A modifier alone creates no listener.
  function exceptions(events: (id: string) => readonly string[] | undefined) {
    return Object.fromEntries(ids.flatMap(id => {
      const names = events(id)
      if (!names?.length) return []
      if (new Set(names).size !== names.length || names.some(e => !registry[id].on?.[e]))
        throw Error('Unknown or repeated listener for ' + id)
      return [[id, [...names].sort()]]
    }))
  }
  return {
    count: ids.length,
    // No in-game abilities to suppress. A modifier or paid ability can exist
    // without a single listener, so inspect the entire registered definition.
    emptyIdentities: ids.filter(id => cards[id].type === 'identity' && !Object.keys(registry[id]).length),
    access: ids.filter(id => registry[id].access),
    empty: ids.filter(id => registry[id].empty),
    install: ids.filter(id => registry[id].install),
    encounter: ids.filter(id => registry[id].encounter),
    rez: ids.filter(id => registry[id].rez),
    steal: ids.filter(id => registry[id].steal),
    score: ids.filter(id => registry[id].score),
    trash: ids.filter(id => registry[id].trash),
    faceup: ids.filter(id => registry[id].faceup),
    stolenActive: ids.filter(id => registry[id].stolenActive),
    persistent: exceptions(id => registry[id].persistent?.on),
    discard: exceptions(id => registry[id].discardTriggers),
    oncePerTrash: ids.filter(id => registry[id].oncePerTrash),
    paidPrevention: ids.filter(id => registry[id].paidPrevention),
    on: byEvent('on'),
    when: byEvent('when'),
  }
}

if (import.meta.main) {
  writeFileSync(new URL('./reactions_registry.json', import.meta.url), JSON.stringify(reactionRegistry()) + '\n')
}
