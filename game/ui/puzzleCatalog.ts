import { useEffect, useState } from 'react'
import { puzzleFormatVersion, type Puzzle } from '../puzzles/types.ts'
import { rpc } from './client.ts'

// The catalog is public and IDs are immutable. Share the request across
// spotlight, library and table without downloading it for other game modes.
let entries: Puzzle[] | undefined
let pending: Promise<Puzzle[]> | undefined
function fetchCatalog() {
  return pending ??= rpc<Puzzle[]>('puzzles', { formatVersion: puzzleFormatVersion }).then(data => entries = data)
    .finally(() => { pending = undefined })
}

export function usePuzzleCatalog(enabled: boolean, id?: string) {
  const [puzzles, set] = useState(entries)
  const [failed, fail] = useState(false)
  const [attempt, retry] = useState(0)
  useEffect(() => {
    if (!enabled) return
    const has = (data: Puzzle[]) => data.length && (!id || data.some(p => p.id === id))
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
