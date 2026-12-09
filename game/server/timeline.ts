import type { Client } from 'pg'
import type { Match } from './model.ts'
import type { Step } from './recording.ts'
import { annotateStep, traceStep } from './tracing.ts'
import { check } from './validation.ts'

export type Decision = Omit<Step, 'frame'> & { turn: number | null; phase: string | null }
const maxMatches = 64
const maxLinks = 32768

// Rows arrive newest first and can include abandoned lines. Replay indexes
// always count from the opening deal on the specified head's parent path.
export function branchPath<T extends Pick<Step, 'rev' | 'parent'>>(rows: T[], head: number) {
  return rows.filter(step => {
    if (step.rev !== head) return false
    head = step.parent
    return true
  }).reverse()
}

// A revision can fall in a gap left by a rewind or a settings change.
// Find the first actual step strictly beyond that revision.
export function afterRevision(path: readonly { rev: number }[], rev: number) {
  let lo = 0, hi = path.length
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2)
    if (path[mid].rev <= rev) lo = mid + 1
    else hi = mid
  }
  return lo
}

// The index is perspective independent. Keep only one line per match,
// bounded by both the number of active matches and the total decisions.
export function timelineReader(db: Client) {
  const lines = new Map<string, { epoch?: number; path: Decision[] }>()
  let retained = 0
  function remove(id: string) {
    retained -= lines.get(id)?.path.length ?? 0
    lines.delete(id)
  }

  async function timeline(m: Match, through = m.head) {
    const cached = lines.get(m.id)
    let path = cached && cached.epoch === m.recordingEpoch ? cached.path : []
    // A rewind can return to an existing ancestor or advance on a new
    // branch before this reader next sees the match. Revisions are never
    // reused within an epoch, even when the branch changes.
    if (path.length && path.at(-1)!.rev > m.head) {
      const end = afterRevision(path, m.head)
      path = path[end - 1]?.rev === m.head ? path.slice(0, end) : []
    }
    const after = path.at(-1)?.rev ?? -1
    if (after !== m.head) {
      const suffix = await traceStep('db.timeline', async () => {
        // Rewinds clear abandoned frames except those retained by reports.
        // Follow the actual parent links to exclude those pinned forks too.
        const { rows } = await db.query<Decision>(
          `SELECT rev,parent,side,turn,phase FROM steps LEFT JOIN decisions USING(id,rev)
           WHERE id=$1 AND rev>$2 AND rev<=$3 AND octet_length(frame)>0 ORDER BY rev DESC`,
          [m.id, after, m.head],
        )
        annotateStep({ rows: rows.length })
        return branchPath(rows, m.head)
      })
      check(suffix.length, 'This position was removed when the match was rewound.')
      const parent = suffix[0].parent
      if (parent !== after) path = path.slice(0, afterRevision(path, parent))
      check(path.length ? parent === path.at(-1)!.rev : parent === -1 && suffix[0].rev === 0,
        'This recording is incomplete.')
      path = path.concat(suffix)
    }
    remove(m.id)
    if (path.length <= maxLinks) {
      lines.set(m.id, { epoch: m.recordingEpoch, path })
      retained += path.length
      while (lines.size > maxMatches || retained > maxLinks) remove(lines.keys().next().value!)
    }
    return through >= m.head ? path : path.slice(0, afterRevision(path, through))
  }

  return { timeline, clear() { lines.clear(); retained = 0 } }
}
