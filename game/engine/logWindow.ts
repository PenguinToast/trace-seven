import type { View } from '../types.ts'
import type { StructuredLog } from './logMessages.ts'
import { sameJSON } from './playbackDelta.ts'

type Window = Pick<View, 'log' | 'logCount' | 'logMessages'>

// An imported companion may retain an earlier spelling. Compare the same
// compact facts as the server, including the speaker and disclosed links.
function facts({ raw, ...row }: StructuredLog) { return row }

// Compare consecutive frames of the same branch and perspective.
export function firstNewLine(previous: Window | undefined, current: Window) {
  if (!previous) return 0
  const { log, logCount } = current
  if (logCount !== undefined && previous.logCount !== undefined) {
    const added = logCount - previous.logCount
    return added > 0 ? Math.max(0, log.length - added) : log.length
  }
  // Legacy tapes only kept a rolling window. Fall back to plain text only
  // when a structured comparison is impossible.
  const [prev, next] = previous.logMessages && current.logMessages
    ? [previous.logMessages.map(facts), current.logMessages.map(facts)] : [previous.log, log]
  let shared = Math.min(prev.length, next.length)
  while (shared && !next.slice(0, shared).every((entry, i) => sameJSON(entry, prev[prev.length - shared + i])))
    shared--
  return shared
}
