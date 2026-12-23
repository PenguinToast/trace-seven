// A different signing key must not change the comparison. Number actual
// events in each seat's stream before following any edges. Never number an
// ID on first *reference*: doing that would silently accept a wrong parent.
import assert from 'node:assert/strict'
import { validOpaqueId } from '../../types.ts'
import { firingStream } from './cascades.mjs'

export function eventStream(native = false) {
  const positions = new Map()
  const transactions = new Set()
  const captions = new Map()
  const eventAt = new Map()
  const firings = firingStream()
  let count = 0

  function resolve(row, key) {
    const ref = row[key]
    if (ref === undefined) return row
    if (!native && Number.isSafeInteger(ref) && ref > 0 && ref <= count) return row
    const position = positions.get(ref)
    assert.ok(position, 'Unresolved ' + key + ' in this seat: ' + JSON.stringify(ref))
    return { ...row, [key]: position }
  }

  // Legacy TS captions use line numbers for references. Prefer the paired
  // board event's exact parent, which may be silent at the same line. A
  // caption-only reminder can instead point at the event owning that line.
  function anchor(at, exact) {
    if (exact !== undefined) return eventAt.get(exact) === at ? exact : undefined
    return captions.get(at)?.eventId
  }

  function cause(value, exact) {
    switch (value?.kind) {
      case 'entry': {
        const { at, ...rest } = value
        const event = anchor(at, exact?.event)
        return event ? { ...rest, kind: 'event', event } : value
      }
      case 'event': return resolve(value, 'event')
      case 'card': {
        if (!native && value.playAt !== undefined && value.playEvent === undefined) {
          const { playAt, ...rest } = value
          const playEvent = anchor(playAt, exact?.playEvent)
          if (playEvent) return { ...rest, playEvent }
        }
        return resolve(value, 'playEvent')
      }
      case 'sources': return { ...value, sources: value.sources.map((v, i) => cause(v, exact?.sources?.[i])) }
      default: return value
    }
  }

  const attributed = row => row.cause ? { ...row, cause: cause(row.cause) } : row

  function capture(view) {
    // The TS reference keeps a suffix, the native driver emits a delta.
    // eventCount counts events, including silent ones, independently of logs.
    const events = view.events ?? []
    const start = view.eventCount - events.length
    assert.ok(Number.isSafeInteger(view.eventCount) && start >= 0 && start <= count && view.eventCount >= count,
      'Gap or rewind in event history at ' + count)
    if (native) assert.equal(start, count, 'Expected one native delta per decision')
    for (const [i, { eventId }] of events.entries()) {
      if (!native && eventId === undefined) continue
      assert.ok(validOpaqueId(eventId), 'Missing or invalid eventId at ' + (start + i + 1))
      const position = start + i + 1
      if (position <= count) assert.equal(positions.get(eventId), position, 'Renamed event in retained window')
      else {
        assert.ok(!positions.has(eventId), 'Reused eventId at ' + position)
        positions.set(eventId, position)
      }
    }
    const previous = count
    count = view.eventCount

    // Only traverse declared EventRef slots. In particular a message or a
    // player's action may have unrelated fields with these same names.
    const out = { ...view }
    if (view.events) out.events = events.map((event, i) => {
      const row = { ...attributed(event), eventId: start + i + 1 }
      if (row.kind === 'resolve') return resolve(row, 'ownerEvent')
      if (row.kind === 'transfer') return resolve(row, 'revealEvent')
      return row
    })
    if (!native && out.events) {
      for (const event of out.events) {
        eventAt.set(event.eventId, event.at)
        if (event.at && !event.offset) captions.set(event.at, event)
      }
    }
    if (view.logMessages) out.logMessages = view.logMessages.map((row, i) => {
      const owner = captions.get(view.logCount - view.logMessages.length + i + 1)
      return row.cause ? { ...row, cause: cause(row.cause, owner?.cause) } : row
    })
    if (view.statChanges) out.statChanges = view.statChanges.map(attributed)
    if (view.resources) out.resources = view.resources.map(({ transactionId, ...row }) => {
      // TS has no per-leg IDs. Validate Rust's IDs independently, then
      // compare the full ordered debits including bank, action and parent.
      if (native) {
        assert.ok(validOpaqueId(transactionId), 'Invalid resource transactionId')
        assert.ok(!transactions.has(transactionId), 'Reused resource transactionId')
        transactions.add(transactionId)
      }
      return resolve(attributed(row), 'fundingEvent')
    })
    for (const field of ['boardReceipts', 'cascades']) {
      if (view[field]) out[field] = view[field].map(row => resolve(row, 'event'))
    }
    const cascades = firings(out, previous)
    if (cascades) out.cascades = cascades
    if (view.agendaWin) out.agendaWin = resolve(view.agendaWin, 'event')
    if (view.resultCause) out.resultCause = cause(view.resultCause)
    return out
  }
  return (view, label) => {
    try {
      return capture(view)
    } catch (error) {
      if (label) error.message = label + (native ? ' Rust: ' : ' TS: ') + error.message
      throw error
    }
  }
}

// Run directly with node --experimental-strip-types rust/rules/causes.mjs.
if (import.meta.main) {
  const { historyComparison } = await import('./history.mjs')
  const { projection } = await import('./projection.mjs')
  const first = 'REVEAL_PARENT_A', second = 'REVEAL_PARENT_B'
  const reveal = { kind: 'reveal', at: 1, ids: ['sure_gamble'] }
  const prior = { logCount: 1, eventCount: 2, events: [reveal, { ...reveal, offset: 1 }] }
  const before = { ...prior, events: prior.events.map((row, i) => ({ ...row, eventId: [first, second][i] })) }
  const later = {
    logCount: 2, eventCount: 3, actions: [],
    events: [{ kind: 'transfer', at: 2, revealEvent: 1, cause: { kind: 'event', event: 2 } }],
    resources: [{ cause: { kind: 'event', event: 1 } }],
    cascades: [{ seq: 7, event: 2, owner: 1, rows: [] }],
    logMessages: [{ message: { key: 'literal {event}', args: { event: first } }, cause: { kind: 'entry', at: 1 } }],
  }
  const ts = eventStream()
  ts(prior)
  const reference = ts({ ...later, events: [...prior.events, ...later.events] })
  function resolve(parent, captionParent = second) {
    const rust = eventStream(true)
    rust(before)
    return rust({
      ...later,
      events: [{ kind: 'transfer', at: 2, eventId: 'TRANSFER_EVENT', revealEvent: first, cause: { kind: 'event', event: second } }],
      logMessages: [{ message: later.logMessages[0].message, cause: { kind: 'event', event: captionParent } }],
      resources: [{ transactionId: 'CREDIT_CHANGE_A', cause: { kind: 'event', event: parent } }],
      cascades: [{ seq: 7, event: second, owner: 1, rows: [] }],
    })
  }
  const matching = resolve(first)
  const debit = { amount: -1, kind: 'storedCredits', side: 'runner', bank: 'Bank', owner: 1 }
  const banks = ['bank-copy-a', 'bank-copy-b'].map((bankUid, i) => ({ ...debit, bankUid, fundingEvent: i + 1 }))
  const paid = { ...prior, resources: banks }
  const observed = banks.map((row, i) => ({
    ...row, transactionId: 'PAYMENT_DEBIT_' + i, fundingEvent: [first, second][i],
  }))
  const compare = resources => historyComparison(eventStream()(paid), eventStream(true)({ ...before, resources }))
  assert.deepEqual(compare(observed), [])
  assert.deepEqual(compare(observed.toReversed()), ['resources'])
  assert.deepEqual(compare([{ ...observed[0], bankUid: banks[1].bankUid }, observed[1]]), ['resources'])
  assert.deepEqual(compare([{ ...observed[0], fundingEvent: second }, observed[1]]), ['resources'])
  assert.throws(() => compare([observed[0], observed[0]]), /Reused resource transactionId/)
  assert.deepEqual(historyComparison(reference, matching, prior, before), [])
  assert.deepEqual(historyComparison(reference, resolve(second), prior, before), ['resources'])
  assert.deepEqual(historyComparison(reference, resolve(first, first), prior, before), ['logMessages'])
  assert.throws(() => resolve('HIDDEN_EVENT_ID'), /Unresolved event/)
  assert.equal(matching.logMessages[0].message.args.event, first)
  const cascades = view => projection(view, { journal: true }).cascades
  assert.deepEqual(cascades(reference), cascades(matching))
  for (const change of [{ owner: 2 }, { event: 1 }, { seq: 8 }]) {
    assert.notDeepEqual(cascades(reference), cascades({ ...matching, cascades: [{ ...matching.cascades[0], ...change }] }))
  }

  // Two identical printed rows of the same physical ice, with an extra
  // caption and a non-firing event in only one journal. Neither raw offset
  // is a firing identity. A wrong pointer must fail even when the other
  // pointer and action key are changed consistently to the preceding row.
  const source = { id: 'eli_1_0', uid: 'ICE_COPY_TOKEN' }
  const action = key => ({ kind: 'subroutine', ...source, key })
  const fire = key => ({
    kind: 'run', side: 'corp', cause: { kind: 'card', ...source }, action: action(key),
  })
  const log = key => ({ ...fire(key), kind: 'ice', message: { key: 'End the run.' } })
  const cascade = { seq: 1, ice: source, rows: [], complete: true }
  const original = {
    actions: [], logCount: 2, eventCount: 2,
    logMessages: [log(first), log(second)],
    events: [{ ...fire(first), at: 1 }, { ...fire(second), at: 2 }],
    cascades: [{ ...cascade, owner: 2, event: 2, action: action(second) }],
  }
  const expected = eventStream()(original)
  const signed = {
    actions: [], logCount: 3, eventCount: 3,
    logMessages: [log(second), { kind: 'other', message: { key: 'Reminder' } }, log(first)],
    events: [
      { ...fire(second), eventId: first, at: 1 },
      { kind: 'effect', type: 'board', eventId: 'TRANSFER_EVENT', at: 2 },
      { ...fire(first), eventId: second, at: 3 },
    ],
    cascades: [{ ...cascade, owner: 3, event: second, action: action(first) }],
  }
  const check = change => eventStream(true)({
    ...signed, cascades: [{ ...signed.cascades[0], ...change }],
  })
  assert.deepEqual(cascades(check({})), cascades(expected))
  assert.ok(historyComparison(expected, check({})).includes('events'))
  assert.throws(() => check({ owner: 1 }), /Wrong cascade caption/)
  assert.throws(() => check({ event: first }), /Wrong cascade caption/)
  assert.throws(() => check({ action: action(second) }), /Wrong cascade invocation/)
  assert.throws(() => check({ action: undefined }), /Wrong cascade invocation/)
  assert.throws(() => check({ ice: { ...source, uid: 'OTHER_COPY' } }), /Wrong cascade source copy/)
  assert.throws(() => check({ event: 'TRANSFER_EVENT' }), /does not refer to a subroutine/)
  assert.notDeepEqual(cascades(expected), cascades(check({ seq: 2 })))
  assert.notDeepEqual(cascades(expected), cascades(check({ owner: 1, event: first, action: action(second) })))
  const afterPrompt = eventStream(true)
  const active = afterPrompt(signed)
  assert.deepEqual(cascades(active), cascades(afterPrompt({ ...signed, events: [], logMessages: [] })))
  assert.throws(() => eventStream()({
    ...original, events: [original.events[0], { ...fire(first), at: 2 }], logMessages: [log(first), log(first)],
  }), /Duplicate firing action/)

  // Identical printed instructions still require distinct physical rows.
  const ice = (...ids) => ({
    uid: 'ice', subs: ids.map(rowId => ({ rowId, label: 'End the run', broken: false, fired: false })),
  })
  const encounter = face => ({
    actions: [], focus: face,
    run: { phase: 'encounter-ice', ice: face.uid, temporaryIce: face },
  })
  const keyed = encounter(ice(first, second))
  assert.deepEqual(projection(keyed, { native: true }), projection(encounter(ice(undefined, undefined))))
  assert.equal(keyed.focus.subs[0].rowId, first)
  assert.throws(() => projection(encounter(ice(first, first)), { native: true }), /Repeated row ID/)
  assert.throws(() => projection({ ...keyed, focus: ice(second, first) }, { native: true }), /Inconsistent copies/)
}
