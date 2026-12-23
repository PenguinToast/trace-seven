import { difference, structured } from './structured.mjs'
import { history } from './projection.mjs'

// The streams use independent seat-local coordinates. A silent event, for
// instance, advances the event count without advancing the caption count.
const caption = new Set(['at', 'owner', 'playAt', 'fundingAt', 'paymentAt', 'eventAt', 'revealAt'])
const invocation = new Set(['play', 'ability', 'subroutine'])

function suffix(rows, added, count) {
  // Do not trim malformed streams into a false match.
  if (!Array.isArray(rows) || rows.length > count) return rows
  if (added === 0) return []
  return added > 0 ? rows.slice(-added) : rows
}

// Supply the previous view of this seat when comparing a retained suffix.
// causes.mjs already resolved event links against this game's full stream.
// Never rebase those links, even when the previous frame had no events.
// Silent event offsets already count from the last caption. Compare them
// directly, including when the previous delta contained no events at all.
export function historyStep(view, previous = {}) {
  const logs = previous?.logCount ?? 0
  const events = previous?.eventCount ?? 0
  const keys = new Map()
  function normalize(row) {
    if (Array.isArray(row)) return row.map(normalize)
    if (!row || typeof row !== 'object') return row
    // Message argument names are free-form, even when named "owner" or
    // "event". Preserve the original text, message keys and arguments.
    if (typeof row.key === 'string' && !invocation.has(row.kind)) return row
    const out = {}
    // Neither property order nor private signing keys identify an action.
    // Share the key map across captions, events and receipts, keeping
    // repeated references and collisions as well as the physical uid.
    for (const name of Object.keys(row).sort()) {
      const v = row[name]
      if (name === 'key' && invocation.has(row.kind) && typeof v === 'string' && v) {
        if (!keys.has(v)) keys.set(v, keys.size)
        out.key = 'invocation-' + keys.get(v)
      } else if (typeof v === 'number' && caption.has(name)) out[name] = v - logs
      else if (v !== undefined) out[name] = normalize(v)
    }
    return out
  }

  const row = {}
  const addedLogs = view.logCount - logs
  const addedEvents = view.eventCount - events
  if (view.logCount !== undefined) row.logCount = Number.isSafeInteger(view.logCount) ? addedLogs : view.logCount
  if (view.eventCount !== undefined) row.eventCount = Number.isSafeInteger(view.eventCount) ? addedEvents : view.eventCount
  for (const key of ['log', 'logMessages']) {
    if (view[key] !== undefined) row[key] = normalize(suffix(view[key], addedLogs, view.logCount))
  }
  // TS omits the events array for an empty history, whereas a fresh
  // native frame emits []. A missing nonempty stream is still a mismatch.
  if (view.events !== undefined) row.events = normalize(suffix(view.events, addedEvents, view.eventCount))
  else if (addedEvents === 0) row.events = []
  for (const key of history) {
    if (view[key] !== undefined && !Object.hasOwn(row, key)) row[key] = normalize(view[key])
  }
  return structured(row)
}

export function historyComparison(reference, native, previousReference, previousNative, report) {
  const expected = historyStep(reference, previousReference)
  const actual = historyStep(native, previousNative)
  return history.filter(key => {
    const detail = difference(actual[key], expected[key], key)
    if (detail) report?.(key, detail)
    return detail
  })
}
