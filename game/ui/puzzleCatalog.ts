import { useEffect, useState } from 'react'
import type { PuzzleListing } from '../puzzles/listing.ts'
import { rpc } from './client.ts'

// The catalog is public and IDs are immutable. Share the request across
// spotlight, library and table without downloading it for other game modes.
let entries: PuzzleListing[] | undefined
let pending: Promise<PuzzleListing[]> | undefined
function fetchCatalog() {
  return pending ??= rpc<PuzzleListing[]>('puzzles').then(data => entries = data)
    .finally(() => { pending = undefined })
}

export function usePuzzleCatalog(enabled: boolean, id?: string) {
  const [puzzles, set] = useState(entries)
  const [failed, fail] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    if (!enabled) return
    const has = (data: PuzzleListing[]) => data.length && (!id || data.some(p => p.id === id))
    fail(false)
    if (entries && has(entries)) {
      set(entries)
      return
    }
    let active = true
    fetchCatalog().then(data => {
      if (!active) return
      if (has(data)) set(data)
      else fail(true)
    }, () => { if (active) fail(true) })
    return () => { active = false }
  }, [enabled, id, attempt])
  return { puzzles, failed, retry: () => retry(n => n + 1) }
}
