import type { BoardEvent, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { identityName, title } from '../cards/names.ts'
import { signedResource, type ChangeRow } from './changeSummary.ts'

export type Landing = {
  side: Side
  label: string
} & ({ zone: 'credits' | 'runCredits' | 'tags' | 'hand' } | { zone: 'card' | 'server'; slot: string })
export type IdentityCue = {
  side: Side
  id: string
  name: string
  landings: Landing[]
}

// Only resolved effects get a trail. Neither a focus change nor the presence
// of an ability in the action list tells us that an identity actually fired.
export function identityCues(previous: View, view: View, events: readonly BoardEvent[], rows: ChangeRow[]) {
  const cues: IdentityCue[] = []
  for (const side of sides) {
    const face = view[side].identity
    if (!face.id) continue
    const outcomes: Landing[] = [], payments: Landing[] = []
    for (const row of rows) {
      for (const delta of row.deltas) {
        if (delta.identity !== face.id || delta.kind === 'storedCredits' || delta.reason === 'expired') continue
        const list = delta.reason === 'paid' ? payments : outcomes
        list.push({ side: delta.side, zone: delta.kind, label: signedResource(delta, true) })
      }
    }
    for (const e of events) {
      if (e.kind === 'run' && e.start?.sourceId === face.id) {
        outcomes.push({ side: 'corp', zone: 'server', slot: e.start.server, label: 'Run' })
      }
      if (e.kind === 'run' && e.outcome?.sourceId === face.id)
        outcomes.push({ side: 'corp', zone: 'server', slot: e.outcome.server, label: 'Run ended' })
      if (!('source' in e) || e.source !== face.id) continue
      if (e.kind === 'draw') outcomes.push({ side: e.side, zone: 'hand', label: 'Draw ' + e.count })
      if (e.kind === 'damage') outcomes.push({ side: 'runner', zone: 'hand', label: e.amount + ' ' + e.type + ' damage' })
      if (e.kind === 'recover') outcomes.push({ side: e.side, zone: 'hand', label: e.side === 'corp' ? 'Archives → HQ' : 'Heap → Grip' })
      if (e.kind === 'install' && e.uid) outcomes.push({ side: e.side, zone: 'card', slot: e.uid, label: 'Install' })
    }
    // Existing payment pulses show what was spent. If a cost and a result
    // land together, point to the result. Repeated payments aren't gains.
    const landings = outcomes.length ? outcomes : payments
    const prior = previous[side].identity
    const flipped = prior.id === face.id && (prior.face ?? 0) !== (face.face ?? 0)
    if (landings.length || flipped) cues.push({ side, id: face.id, name: identityName(title(face)), landings })
  }
  return cues
}
