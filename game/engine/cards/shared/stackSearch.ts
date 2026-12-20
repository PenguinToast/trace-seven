import { declaresRule } from '../../../reboot.ts'
// Search reactions resolve before choosing a matching card. Keep the search
// type and parameters in the save if a reaction interrupts the search.
import { registry, type Definition, type Flow, type StackSearch as Search } from '../../api.ts'
import { mechanic } from '../../effects.ts'

// Collected only while importing the card modules. Runtime and restore
// dispatch through the same public definition as other printed abilities.
const pending: Record<string, Definition> = Object.create(null)
export function installStackSearches() {
  for (const [id, rule] of Object.entries(pending)) {
    if (!registry[id]) throw Error('No definition for stack search ' + id)
    registry[id].resumeStackSearch = rule.resumeStackSearch
    delete pending[id]
  }
}

const search = mechanic(
  'stack-search',
  function* ({ searchId, ...data }: Search & { searchId: string }) {
    return yield* registry[searchId].resumeStackSearch!(data)
  },
  (child, state) =>
    !!registry[state.searchId]?.resumeStackSearch &&
    (!state.p || declaresRule(state.p.id, state.searchId)) &&
    child.event === 'searchedStack',
)

export function stackSearch<D extends Search>(id: string, pick: (data: D) => Flow) {
  if (pending[id]) throw Error('Duplicate stack search ' + id)
  pending[id] = { resumeStackSearch: data => pick(data as D) }
  return (data: D): Flow =>
    data.stack !== false && data.g.observes('searchedStack')
      ? search.resolve({ ...data, searchId: id }, data.g.emit('searchedStack'))
      : pick(data)
}
