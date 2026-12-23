// Share the recording schema so that a server label, physical source or
// choice value is never discarded just because of its property name.
import { isDeepStrictEqual } from 'node:util'
import { validMessageData } from '../../engine/messages.ts'
import { visitCaptions } from '../../engine/recordedMessages.ts'

const emptySeat = { identity: {}, hand: [], discard: [], scored: [], other: [] }
const emptyBoard = { corp: emptySeat, runner: emptySeat, servers: [], rig: [], actions: [] }

// Apply the same comparison to a full projection and its independently
// checked control, history and playback subsets. Work on a wire copy only.
export function structured(view) {
  const wire = JSON.parse(JSON.stringify(view))
  const board = { ...emptyBoard, ...wire }
  visitCaptions(board, (row, text, message) => {
    // A missing or malformed translation must still differ from a correct
    // one. Do not infer keys from a string, even if it looks like a key.
    if (typeof row[text] === 'string' && validMessageData(row[message])) delete row[text]
  })
  if (Array.isArray(board.logMessages)) {
    let complete = true
    for (const row of board.logMessages) {
      if (!validMessageData(row?.message)) {
        complete = false
        continue
      }
      if (typeof row.raw === 'string') delete row.raw
      if (row.variant === 'lower' || row.variant === 'original') delete row.variant
    }
    if (complete && Array.isArray(board.log) && board.log.length === board.logMessages.length) delete board.log
  }
  for (const name of Object.keys(emptyBoard)) if (!Object.hasOwn(wire, name)) delete board[name]
  return board
}

// Report the first change in each lane. A translated caption should neither
// hide an altered price or event link nor become the identity of a decision.
export function difference(actual, expected, root = '') {
  if (isDeepStrictEqual(actual, expected)) return
  const first = {}
  function visit(a, b, path, message = false) {
    if (first.gameplay && first.messages) return
    message ||= validMessageData(a) || validMessageData(b)
    if (a && b && typeof a === 'object' && typeof b === 'object' && Array.isArray(a) === Array.isArray(b)) {
      for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
        if (!isDeepStrictEqual(a[key], b[key])) visit(a[key], b[key], path ? path + '.' + key : key, message)
      }
    } else {
      const lane = message ? 'messages' : 'gameplay'
      const show = x => String(JSON.stringify(x)).slice(0, 130)
      first[lane] ??= lane + ' ' + path + '  actual ' + show(a) + '  expected ' + show(b)
    }
  }
  visit(actual, expected, root)
  return [first.gameplay, first.messages].filter(Boolean).join('\n') || 'Different structure at ' + root
}
