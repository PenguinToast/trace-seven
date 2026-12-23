import assert from 'node:assert/strict'
import { validOpaqueId } from '../../types.ts'
import { validMessageData } from '../../engine/messages.ts'

// A cascade names one particular firing, not just a printed row. The
// streams can disagree about incidental reminders and silent transfers.
// Number firings when the underlying event occurs, never on a reference.
// Keep the raw journal untouched for the separate history comparison.
export function firingStream() {
  const fired = new Map()
  const keys = new Set()
  return (view, previous) => {
    for (const event of view.events ?? []) {
      const { eventId, action, at, ...body } = event
      if (eventId <= previous || event.kind !== 'run' || action?.kind !== 'subroutine'
        || event.cause?.kind !== 'card' || event.offset) continue
      const i = at - view.logCount + (view.logMessages?.length ?? 0) - 1
      const log = view.logMessages?.[i]
      assert.equal(log?.kind, 'ice', 'Missing firing caption at ' + at)
      assert.ok(validMessageData(log.message), 'Missing structured firing message at ' + at)
      assert.ok(validOpaqueId(action.key), 'Missing firing action key')
      assert.equal(event.cause.id, action.id, 'Wrong firing source print')
      assert.equal(event.cause.uid, action.uid, 'Wrong firing source copy')
      assert.ok(!keys.has(action.key), 'Duplicate firing action at ' + at)
      assert.deepEqual(log.action, action, 'Firing caption has the wrong invocation')
      keys.add(action.key)
      const { action: _, raw, ...caption } = log
      fired.set(eventId, { at, action, body, caption, ordinal: fired.size + 1 })
    }
    return view.cascades?.map(c => {
      const f = fired.get(c.event)
      // A pending cascade can be projected before it has fired any row.
      if (!f && c.action === undefined) return c
      assert.ok(f, 'Cascade does not refer to a subroutine firing: ' + c.event)
      assert.equal(c.owner, f.at, 'Wrong cascade caption for event ' + c.event)
      assert.deepEqual(c.action, f.action, 'Wrong cascade invocation for event ' + c.event)
      assert.equal(c.ice?.uid, f.action.uid, 'Wrong cascade source copy')
      assert.equal(c.ice?.id, f.action.id, 'Wrong cascade source print')
      return {
        ...c,
        event: { firing: f.ordinal, body: f.body },
        owner: { firing: f.ordinal, caption: f.caption },
      }
    })
  }
}

// The server assigns seat-local transcript and event indices. Compare the
// instruction, its physical source, and the identity of repeated action
// references without depending on either engine's private signing key.
export function cascadeRows(cascades, journal) {
  const keys = new Map()
  return cascades?.map(({ owner, event, action, ...row }) => {
    // The separate AI-only driver does not create a transcript. Both
    // server drivers supply the exact event and its visible caption.
    if (journal) {
      if (owner !== undefined) row.owner = owner
      if (event !== undefined) row.event = event
    }
    if (action) {
      const { key } = action
      if (!keys.has(key)) keys.set(key, keys.size)
      row.action = { ...action, key: key ? keys.get(key) : key }
    }
    return row
  })
}
