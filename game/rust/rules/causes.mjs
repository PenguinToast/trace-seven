// A different signing key must not change the comparison. Number actual
// events in each seat's stream before following any edges. Never number an
// ID on first *reference*: doing that would silently accept a wrong parent.
import assert from 'node:assert/strict'
import { validOpaqueId } from '../../types.ts'
import { firingStream } from './cascades.mjs'

export function eventStream() {
  const positions = new Map()
  const transactions = new Set()
  const firings = firingStream()
  let count = 0

  function resolve(row, key) {
    const ref = row[key]
    if (ref === undefined) return row
    const position = positions.get(ref)
    assert.ok(position, 'Unresolved ' + key + ' in this seat: ' + JSON.stringify(ref))
    return { ...row, [key]: position }
  }

  function cause(value) {
    switch (value?.kind) {
      case 'event': return resolve(value, 'event')
      case 'card': return resolve(value, 'playEvent')
      case 'sources': return { ...value, sources: value.sources.map(cause) }
      default: return value
    }
  }

  const attributed = row => row.cause ? { ...row, cause: cause(row.cause) } : row

  function capture(view) {
    // eventCount counts events, including silent ones, independently of logs.
    const events = view.events ?? []
    const start = view.eventCount - events.length
    assert.ok(Number.isSafeInteger(view.eventCount), 'Missing event count')
    assert.equal(start, count, 'Expected one native delta per decision')
    for (const [i, { eventId }] of events.entries()) {
      const position = start + i + 1
      assert.ok(validOpaqueId(eventId), 'Missing or invalid eventId at ' + position)
      assert.ok(!positions.has(eventId), 'Reused eventId at ' + position)
      positions.set(eventId, position)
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
    if (view.logMessages) out.logMessages = view.logMessages.map(attributed)
    if (view.statChanges) out.statChanges = view.statChanges.map(attributed)
    if (view.resources) out.resources = view.resources.map(({ transactionId, ...row }) => {
      assert.ok(validOpaqueId(transactionId), 'Invalid resource transactionId')
      assert.ok(!transactions.has(transactionId), 'Reused resource transactionId')
      transactions.add(transactionId)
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
      if (label) error.message = label + ': ' + error.message
      throw error
    }
  }
}

// Run directly with node --experimental-strip-types rust/rules/causes.mjs.
if (import.meta.main) {
  const { projection } = await import('./projection.mjs')
  const first = 'REVEAL_PARENT_A', second = 'REVEAL_PARENT_B'
  const reveal = { kind: 'reveal', at: 1, ids: ['sure_gamble'] }
  const prior = { logCount: 1, eventCount: 2, events: [reveal, { ...reveal, offset: 1 }] }
  const before = { ...prior, events: prior.events.map((row, i) => ({ ...row, eventId: [first, second][i] })) }
  const later = {
    logCount: 2, eventCount: 3, actions: [],
    events: [{ kind: 'transfer', at: 2, eventId: 3, revealEvent: 1, cause: { kind: 'event', event: 2 } }],
    resources: [{ cause: { kind: 'event', event: 1 } }],
    cascades: [{ seq: 7, event: 2, owner: 1, rows: [] }],
    logMessages: [{ message: { key: 'literal {event}', args: { event: first } }, cause: { kind: 'event', event: 2 } }],
  }
  function resolve(parent, captionParent = second) {
    const rust = eventStream()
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
  const observed = banks.map((row, i) => ({
    ...row, transactionId: 'PAYMENT_DEBIT_' + i, fundingEvent: [first, second][i],
  }))
  const debits = resources => eventStream()({ ...before, resources }).resources
  assert.deepEqual(debits(observed), banks)
  assert.notDeepEqual(debits(observed.toReversed()), banks)
  assert.notDeepEqual(debits([{ ...observed[0], bankUid: banks[1].bankUid }, observed[1]]), banks)
  assert.notDeepEqual(debits([{ ...observed[0], fundingEvent: second }, observed[1]]), banks)
  assert.throws(() => debits([observed[0], observed[0]]), /Reused resource transactionId/)
  assert.deepEqual(matching, later)
  assert.notDeepEqual(resolve(second).resources, later.resources)
  assert.notDeepEqual(resolve(first, first).logMessages, later.logMessages)
  assert.throws(() => resolve('HIDDEN_EVENT_ID'), /Unresolved event/)
  assert.equal(matching.logMessages[0].message.args.event, first)
  const cascades = view => projection(view, { journal: true }).cascades
  assert.deepEqual(cascades(later), cascades(matching))
  for (const change of [{ owner: 2 }, { event: 1 }, { seq: 8 }]) {
    assert.notDeepEqual(cascades(later), cascades({ ...matching, cascades: [{ ...matching.cascades[0], ...change }] }))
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
    events: [{ ...fire(first), eventId: first, at: 1 }, { ...fire(second), eventId: second, at: 2 }],
    cascades: [{ ...cascade, owner: 2, event: second, action: action(second) }],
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
  const check = change => eventStream()({
    ...signed, cascades: [{ ...signed.cascades[0], ...change }],
  })
  assert.deepEqual(cascades(check({})), cascades(expected))
  assert.notDeepEqual(expected.events, check({}).events)
  assert.throws(() => check({ owner: 1 }), /Wrong cascade caption/)
  assert.throws(() => check({ event: first }), /Wrong cascade caption/)
  assert.throws(() => check({ action: action(second) }), /Wrong cascade invocation/)
  assert.throws(() => check({ action: undefined }), /Wrong cascade invocation/)
  assert.throws(() => check({ ice: { ...source, uid: 'OTHER_COPY' } }), /Wrong cascade source copy/)
  assert.throws(() => check({ event: 'TRANSFER_EVENT' }), /does not refer to a subroutine/)
  assert.notDeepEqual(cascades(expected), cascades(check({ seq: 2 })))
  assert.notDeepEqual(cascades(expected), cascades(check({ owner: 1, event: first, action: action(second) })))
  const afterPrompt = eventStream()
  const active = afterPrompt(signed)
  assert.deepEqual(cascades(active), cascades(afterPrompt({ ...signed, events: [], logMessages: [] })))
  assert.throws(() => eventStream()({
    ...original, events: [original.events[0], { ...fire(first), eventId: second, at: 2 }], logMessages: [log(first), log(first)],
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
