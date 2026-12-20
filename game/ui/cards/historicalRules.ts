import { useSyncExternalStore } from 'react'
import { browserDataEnabled, loadPack } from '../../browserData.ts'
import { workshopCards } from '../../catalog.ts'

// Metadata and titles are synchronous even in the split build. Opt into
// historical text once a table, inspector or rules search needs it. Keep
// that scope for subsequent language switches in the same session.
let requested = false
const listeners = new Set<() => void>()
function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}
const snapshot = () => requested
export function useHistoricalDemand() {
  return useSyncExternalStore(subscribe, snapshot, snapshot)
}
export function requestHistoricalRules() {
  if (requested || !browserDataEnabled) return
  requested = true
  // Pure lookups such as a rules search can run during a React render.
  queueMicrotask(() => listeners.forEach(notify => notify()))
}

export type HistoricalText = Record<string, string[]>
let pending: Promise<void> | undefined
export function loadHistoricalRules() {
  return pending ??= loadPack<HistoricalText>('rules-en').then(pack => {
    // Keep card references held by title, face, art and deck indexes valid.
    // The provider rebuilds the language and its search caches after loading.
    for (const [id, texts] of Object.entries(pack)) {
      const card = workshopCards[id]
      card.text = texts[0]
      card.faces.forEach((face, i) => { face.text = texts[i + 1] })
    }
  }).catch(error => {
    pending = undefined
    throw error
  })
}
