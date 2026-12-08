import { english, joinMessages, msg, named } from '../../engine/messages.ts'
import type { BoardEvent, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { identityName, title, titleMessage } from '../cards/names.ts'
import { damage } from '../../engine/logMessages.ts'
import { signedResource, type ChangeRow } from './changeSummary.ts'
import { resourceLabel } from './feedbackText.ts'
import type { Language } from '../i18n/translator.ts'
import { pileName } from './piles.ts'

export type Landing = {
  side: Side
  label: string
} & ({ zone: 'credits' | 'runCredits' | 'tags' | 'badPub' | 'hand' | 'deck' | 'discard' } | { zone: 'card'; slot: string })
export type IdentityCue = {
  side: Side
  id: string
  name: string
  landings: Landing[]
}

// Only resolved effects get a trail. Neither a focus change nor the presence
// of an ability in the action list tells us that an identity actually fired.
export function identityCues(previous: View, view: View, events: readonly BoardEvent[], rows: ChangeRow[], language?: Language) {
  const render = language?.translate ?? english
  const cues: IdentityCue[] = []
  for (const side of sides) {
    const face = view[side].identity
    if (!face.id) continue
    const outcomes: Landing[] = [], payments: Landing[] = []
    let shuffle: Landing | undefined
    let runEffect = false
    for (const row of rows) {
      for (const delta of row.deltas) {
        if (delta.identity !== face.id || delta.kind === 'storedCredits' || delta.reason === 'expired') continue
        const list = delta.reason === 'paid' ? payments : outcomes
        const label = language ? resourceLabel(delta, true, language) : signedResource(delta, true)
        list.push({ side: delta.side, zone: delta.kind, label })
      }
    }
    for (const e of events) {
      // Uplink and Trace own the route to the marker. Keep the portrait
      // ring without drawing a second line to the server title.
      if (e.kind === 'run' && (e.start?.sourceId === face.id || e.outcome?.sourceId === face.id))
        runEffect = true
      if (!('source' in e) || e.source !== face.id) continue
      if (e.kind === 'draw') outcomes.push({ side: e.side, zone: 'hand', label: render(msg('Draw {0}', e.count)) })
      if (e.kind === 'damage') outcomes.push({ side: 'runner', zone: 'hand', label: render(damage(e.amount, e.type)) })
      // Link the public piles, never the card selected during a search.
      if (e.kind === 'recover' || e.kind === 'transfer') {
        const from = e.kind === 'recover' ? 'discard' : e.from
        const zone = e.kind === 'recover' ? 'hand' : e.destination
        const path = joinMessages([msg(pileName(e.side, from)), msg(pileName(e.side, zone))], ' → ')
        outcomes.push({ side: e.side, zone, label: render(path) })
      }
      if (e.kind === 'return') outcomes.push({ side: e.side, zone: e.destination, label: render(msg('Returned to {0}', msg(pileName(e.side, e.destination)))) })
      if (e.kind === 'sabotage') outcomes.push({ side: e.side, zone: 'discard', label: render(named('Sabotage {n}', { n: e.hq + e.rd })) })
      if (e.kind === 'shuffle') shuffle = { side: e.side, zone: 'deck', label: render(msg('Shuffle {0}', msg(pileName(e.side, 'deck')))) }
      if (e.kind === 'install' && e.uid) outcomes.push({ side: e.side, zone: 'card', slot: e.uid, label: render(msg('Install')) })
    }
    // A search can also shuffle. Follow the result if there was one.
    if (!outcomes.length && shuffle) outcomes.push(shuffle)
    // Existing payment pulses show what was spent. If a cost and a result
    // land together, point to the result. Repeated payments aren't gains.
    const landings = outcomes.length ? outcomes : payments
    const prior = previous[side].identity
    const flipped = prior.id === face.id && (prior.face ?? 0) !== (face.face ?? 0)
    if (landings.length || flipped || runEffect) {
      const original = title(face)
      cues.push({ side, id: face.id, name: identityName(render(titleMessage(face)), original), landings })
    }
  }
  return cues
}
