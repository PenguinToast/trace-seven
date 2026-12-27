import assert from 'node:assert/strict'
import test from 'node:test'
import rows from './transcriptRows.json' with { type: 'json' }
import { compactAction, compactView, restoreAction, restoreView } from '../../engine/recordedMessages.ts'
import { promoteView } from '../../engine/promoteReplay.ts'
import { cardAlias, english, msg } from '../../engine/messages.ts'
import { compactLog, concede, event, restoreLog, turn } from '../../engine/logMessages.ts'
import { packBoard } from '../../engine/playback.ts'
import { movementOwner } from '../../engine/recordedLinks.ts'
import { checkStoredBoard, positionBudget, view } from '../../engine/replayBoard.ts'
import { playbackVersion } from '../../protocol.ts'
import { decodeLiveView } from '../../ui/liveMessages.ts'
import { examples } from '../ui/examples.ts'

const samples = examples('transcript')

test('Stable event links survive recording and reject forged targets in a complete window', () => {
  const baseline = samples.frame('opening').runner
  const reveal = { kind: 'reveal', side: 'runner', at: 1, ids: ['mayfly'], from: 'deck', eventId: 'zzzzzzzzzzzzzz' } as const
  const transfer = {
    kind: 'transfer', side: 'runner', at: 2, from: 'deck', destination: 'hand', revealed: true,
    eventId: 'aaaaaaaaaaaaaa', revealEvent: reveal.eventId,
  } as const
  const board = { ...baseline, events: [reveal, transfer], eventCount: 2 }
  const valid = (events: unknown[]) => view({ ...board, events }, positionBudget())
  assert.ok(view(board, positionBudget()))
  const stored = JSON.parse(JSON.stringify(compactView(board)))
  checkStoredBoard(stored)
  const restored = restoreView(stored)
  assert.deepEqual(restored.events, board.events)
  assert.equal(movementOwner(restored, restored.events![1], 0), 1)
  assert.ok(!valid([transfer, reveal]))
  assert.ok(!valid([{ ...reveal, eventId: transfer.eventId }, transfer]))
  assert.ok(!valid([{ kind: 'draw', side: 'runner', at: 1, count: 1, eventId: reveal.eventId }, transfer]))
  for (const eventId of [undefined, 'short', '.'.repeat(14), 'x'.repeat(65)])
    assert.ok(!valid([reveal, { ...transfer, eventId }]))
  for (const revealEvent of [1, undefined, transfer.eventId, 'bbbbbbbbbbbbbb'])
    assert.ok(!valid([reveal, { ...transfer, revealEvent }]))
  const expired = { ...transfer, revealEvent: 'bbbbbbbbbbbbbb', revealAt: 1 }
  const clipped = { ...board, eventCount: 3, events: [reveal, expired] }
  assert.ok(view(clipped, positionBudget()))
  assert.equal(movementOwner(clipped, expired, 0), undefined)
  const legacy = [{ ...reveal, eventId: undefined }, { ...transfer, eventId: undefined, revealEvent: 1 }]
  assert.ok(valid(legacy))
  assert.equal(movementOwner({ ...board, events: legacy }, legacy[1], 0), 1)
})

test('Structured caption and receipt causes use the exact prior play, even if another copy has the same name', () => {
  const play = { kind: 'play', side: 'runner', id: 'deep_dive', uid: 'copy1', at: 0, eventId: 'zzzzzzzzzzzzzz' } as const
  const other = { ...play, uid: 'copy2', eventId: 'aaaaaaaaaaaaaa' }
  const cause = { kind: 'card', id: play.id, uid: play.uid, playEvent: play.eventId } as const
  const charge = { kind: 'effect', type: 'payment', at: 0, eventId: 'bbbbbbbbbbbbbb', cause } as const
  const line = { ...event(msg('Cost')), cause: { kind: 'event', event: charge.eventId } } as const
  const board = {
    ...samples.frame('opening').runner, log: [line.raw], logCount: 1, logMessages: [line],
    events: [play, other, charge], eventCount: 3,
  }
  const stored = { ...packBoard(board), actions: [] }
  checkStoredBoard(stored)
  const expanded = restoreView(structuredClone(stored))
  assert.deepEqual(expanded.logMessages?.[0].cause, line.cause)
  assert.deepEqual(expanded.events?.[2].cause, cause)
  for (const invalid of [
    { ...cause, playEvent: other.eventId }, { ...cause, playEvent: charge.eventId },
    { ...cause, playEvent: undefined, playAt: 1 }, { kind: 'entry', at: 1 },
  ]) assert.ok(!view({ ...board, events: [play, other, { ...charge, cause: invalid }] }, positionBudget()))
  assert.ok(!view({ ...board, events: [play, other, { ...charge, at: 1 }] }, positionBudget()))
})

test('stored positions drop captions without changing live views or exposing another seat’s log', () => {
  const frame = samples.frame('karuna')
  const corp = frame.corp
  corp.focus = corp.servers[0].ice[0]
  corp.promptMessage = msg('Access {0}', cardAlias('Karunā'))
  corp.prompt = english(corp.promptMessage)
  corp.log.push('Retired private Corp wording')
  delete corp.logMessages
  assert.ok(promoteView(corp, true))
  const before = JSON.stringify(frame)
  const stored = JSON.parse(JSON.stringify({
    corp: compactView(corp), runner: compactView(frame.runner),
    omni: compactView(frame.omni!), spectator: compactView(frame.spectator!),
  }))
  assert.equal(JSON.stringify(frame), before)
  assert.equal(stored.corp.prompt, undefined)
  assert.deepEqual(stored.corp.promptMessage, corp.promptMessage)
  assert.equal(stored.corp.actions[0].label, undefined)
  assert.equal(stored.corp.focus.subs[0].label, undefined)
  assert.equal(stored.corp.servers[0].ice[0].subs[0].label, undefined)
  assert.equal(stored.corp.servers[0].label, 'HQ')
  for (const view of [stored.corp, stored.runner, stored.omni, stored.spectator]) {
    assert.equal(view.log, undefined)
    assert.ok(view.logMessages.every((line: object) => !('raw' in line)))
    if (view !== stored.corp) assert.ok(!JSON.stringify(view).includes('Retired private Corp wording'))
  }
  assert.equal(stored.corp.logMessages.at(-1).message.key, '@legacy')
  for (const side of ['corp', 'runner', 'omni', 'spectator'] as const)
    assert.deepEqual(restoreView(stored[side]), JSON.parse(before)[side])
})

test('native and browser readers agree on canonical captions and rejected rows', () => {
  const board = samples.frame('opening').runner
  const liveRow = (row: unknown) => decodeLiveView({ ...board, log: undefined, logMessages: [row] })
  for (const { row, english } of rows.valid) {
    const { variant, ...canonical } = row
    const restored = restoreLog(row)
    assert.deepEqual(restored, { ...canonical, raw: english })
    assert.deepEqual(compactLog(restored), canonical)
    assert.deepEqual(liveRow(row).logMessages, [restored])
    assert.deepEqual(liveRow(restored).log, [english])
  }
  for (const row of rows.invalid) {
    assert.throws(() => restoreLog(row))
    assert.throws(() => liveRow(row))
  }
})

test('an expanded live caption from an earlier server still checks its own disclosures', () => {
  const raw = 'Runner removes 2 tags'
  const line = { ...event(msg('Runner loses {0} tags', 2)), raw }
  const board = { ...samples.frame('opening').runner, log: [raw], logMessages: [line] }
  assert.deepEqual(decodeLiveView({ ...board }).logMessages, [line])
  assert.throws(() => decodeLiveView({ ...board, log: ['Keep hand'] }))
  assert.throws(() => decodeLiveView({ ...board, logMessages: [{ ...line, cause: { kind: 'hidden', id: 'jailbreak' } }] }))
})

test('compact logs use one message, including after reading old spelling flags', () => {
  const known = [
    turn(8, 'runner'), concede('corp'),
    { ...event(msg('Runner loses {0} tags', 2)), raw: 'Runner removes 2 tags' },
    { ...event(msg('Spent {0} credits from {1}', 2, cardAlias('Cezve'))), raw: 'Spent 2 from Cezve' },
    { ...event(msg('Corp places {0} advancement counters on {1}', 2, cardAlias('Ice Wall'))), raw: 'Corp places 2 advancement on Ice Wall' },
  ]
  for (const line of known) {
    const saved = compactLog(line)
    assert.ok(!('raw' in saved))
    assert.ok(!('variant' in saved))
    const canonical = { ...line, raw: english(line.message) }
    assert.deepEqual(restoreLog(saved), canonical)
    for (const variant of ['lower', 'original']) {
      const restored = restoreLog({ ...saved, variant })
      assert.deepEqual(restored, canonical)
      assert.deepEqual(compactLog(restored), saved)
    }
    assert.throws(() => restoreLog({ ...saved, raw: line.raw }))
    assert.throws(() => restoreLog({ ...saved, variant: 'unknown' }))
  }
  assert.throws(() => restoreLog({ ...compactLog(known[0]), turn: 9 }))
  assert.throws(() => restoreLog({ ...compactLog(known[0]), message: { key: '{missing}' } }))
})

test('recorded causes can precede the log window but cannot disclose hidden prints or point forward', () => {
  const entry = (at: number) => ({ kind: 'entry' as const, at })
  const caption = { ...event(msg('Draw a card')), cause: entry(4) }
  const movement = { kind: 'transfer', side: 'corp', from: 'deck', destination: 'hand',
    at: 40, offset: 1, cause: entry(40) } as const
  const limit = { stat: 'handSize', side: 'corp', from: 5, to: 7, cause: entry(40) } as const
  const board = { ...packBoard({
    ...samples.frame('opening').corp, logCount: 40, log: [caption.raw], logMessages: [caption], eventCount: undefined, events: [movement],
    statChanges: [limit],
    resources: [{ side: 'corp', kind: 'credits', amount: 1, source: 'Gain credit', sourceMessage: msg('Gain credit'),
      owner: 'unannounced', cause: { kind: 'rule', rule: 'credit' } }],
  }), actions: [] }
  checkStoredBoard(board)
  assert.ok(view(board, positionBudget(playbackVersion)))
  const restored = restoreView(structuredClone(board))
  assert.deepEqual(restored.logMessages, [caption])
  assert.deepEqual(restored.events, [movement])
  assert.deepEqual(restored.statChanges, [limit])
  assert.equal(restored.resources![0].cause?.kind, 'rule')

  const resource = board.resources![0]
  for (const patch of [
    { logMessages: [{ ...compactLog(caption), cause: entry(40) }] },
    { logMessages: [{ ...compactLog(caption), cause: { kind: 'card', id: 'jailbreak', uid: 'event1', playAt: 40 } }] },
    { agendaWin: { source: 'offworld_office', previous: 5, at: 40 } }, // Transfer, not an award.
    { logMessages: [{ ...compactLog(caption), cause: { kind: 'hidden', id: 'karuna' } }] },
    { events: [{ ...movement, offset: undefined }] },
    { events: [{ ...movement, at: 39 }] },
    { statChanges: [{ ...limit, cause: entry(41) }] },
    { statChanges: [{ ...limit, uid: 'private-copy' }] },
    { resources: [{ ...resource, cause: entry(41) }] },
    { resources: [{ ...resource, owner: 40 }] },
  ]) {
    const invalid = { ...board, ...patch }
    assert.throws(() => checkStoredBoard(invalid))
    assert.equal(view(invalid, positionBudget(playbackVersion)), false)
  }
})

test('public actions survive compact playback and expired captions without naming a hidden granting card', () => {
  const action = { kind: 'play', id: 'deep_dive', uid: 'runner1', key: 'first-play-key' } as const
  const { id, uid } = action
  const line = { ...event(msg('Card ability')), cause: { kind: 'hidden' } as const, action }
  const cause = { kind: 'card', id, uid, playAt: 1 } as const
  const original = {
    ...samples.frame('opening').runner, logCount: 1, log: [line.raw], logMessages: [line], eventCount: 2,
    events: [
      { kind: 'play', at: 1, side: 'runner', id, uid, cause: line.cause, action },
      { kind: 'aside', at: 1, offset: 1, side: 'corp', from: 'deck', ids: ['offworld_office'], cause, action },
    ],
    boardReceipts: [{ kind: 'clickCost', at: 1, side: 'runner', amount: -1, action }],
    statChanges: [{ stat: 'points', side: 'runner', from: 5, to: 7, cause, action }],
    resources: [{ kind: 'credits', side: 'runner', amount: -2, owner: 'payment', cause, action,
      source: 'Deep Dive', sourceMessage: cardAlias('Deep Dive'), sourceId: id, sourceUid: uid }],
    winner: 'runner', resultAction: action,
  } satisfies import('../../types.ts').View
  const board = { ...packBoard(original), actions: [] }
  checkStoredBoard(board)
  assert.ok(view(board, positionBudget(playbackVersion)))
  const restored = restoreView(JSON.parse(JSON.stringify(board)))
  for (const field of ['logMessages', 'events', 'boardReceipts', 'statChanges', 'resources', 'resultAction'] as const)
    assert.deepEqual(restored[field], original[field])
  const rolled = { ...board, logMessages: [], events: [] }
  checkStoredBoard(rolled)
  assert.ok(view(rolled, positionBudget(playbackVersion)))

  for (const patch of [
    { winner: undefined }, { resultAction: { ...action, kind: 'ability' } },
    { boardReceipts: [{ ...board.boardReceipts![0], action: { ...action, uid: 'runner2' } }] },
    { resources: [{ ...board.resources![0], action: { ...action, id: 'jailbreak' } }] },
    { events: [{ ...board.events![0], uid: 'runner2' }] },
    { events: [{ ...board.events![0], grantedBy: { ...action, key: 'other-play-key' } }] },
    { runner: { ...board.runner, hand: [{ uid }] } },
  ]) {
    const invalid = { ...board, ...patch }
    assert.throws(() => checkStoredBoard(invalid))
    assert.equal(view(invalid, positionBudget(playbackVersion)), false)
  }
  for (const invalid of [
    { kind: 'hidden' }, { kind: 'ability' }, { uid: undefined }, { id: 'unknown' }, { key: 'short' }, { key: 'first/play/key' },
    { private: 'original copy' },
  ]) assert.throws(() => restoreLog({ ...compactLog(line), action: { ...action, ...invalid } }))
  assert.throws(() => restoreLog({ ...compactLog(line), cause: { kind: 'hidden', action } }))
})

test('a saved effect borrows only its own disclosed print or copy and keeps independent funding and ownership', () => {
  const cause = { kind: 'card', id: 'funhouse', uid: 'ice1' } as const
  const parent = { kind: 'entry', at: 1 } as const
  const line = event(msg('Card ability'))
  const original = {
    ...samples.frame('opening').runner, logCount: 2, log: [line.raw, line.raw], eventCount: undefined,
    logMessages: [{ ...line, cause }, { ...line, cause: parent }],
    events: [
      { kind: 'draw', side: 'runner', count: 1, source: cause.id, at: 1 },
      { kind: 'trash', side: 'corp', at: 2, role: 'cost', owner: 1 },
      { kind: 'shuffle', side: 'corp', at: 2, offset: 1, cause: { kind: 'hidden' } },
    ],
    resources: [{
      side: 'runner', kind: 'storedCredits', amount: -2, reason: 'paid', owner: 1,
      sourceId: cause.id, source: 'Funhouse', sourceMessage: cardAlias('Funhouse'),
      bankUid: 'cezve1', bank: 'Cezve', bankMessage: cardAlias('Cezve'),
    }],
  } satisfies import('../../types.ts').View
  const compact = { ...packBoard(original), actions: [] }
  checkStoredBoard(compact)
  assert.ok(!('source' in compact.events![0]))
  assert.ok(!('owner' in compact.events![1]))
  assert.equal(compact.resources![0].sourceId, undefined)
  assert.equal(compact.resources![0].bankUid, 'cezve1')
  const read = restoreView(structuredClone(compact))
  assert.deepEqual(read.events, original.events)
  assert.deepEqual(read.resources, original.resources)
  const missing = { ...compact, logMessages: compact.logMessages!.slice(1) }
  assert.throws(() => restoreView(structuredClone(missing)), /recorded source link/)
})

test('a breach replacement can borrow its caption without changing the ongoing run or another copy', () => {
  const source = { id: 'chastushka', uid: 'runner1' }
  const replacement = { server: 'hq', source }
  const line = event(msg('Card ability'))
  const original = {
    ...samples.frame('opening').runner, logCount: 1, log: [line.raw], eventCount: undefined,
    logMessages: [{ ...line, cause: { kind: 'card', ...source } }],
    run: { server: 'hq', phase: 'breach', position: 0, replacement },
    events: [{ kind: 'run', side: 'runner', at: 1, replacement }],
  } satisfies import('../../types.ts').View
  const compact = { ...packBoard(original), actions: [] }
  checkStoredBoard(compact)
  assert.deepEqual(compact.run?.replacement?.source, source)
  assert.deepEqual(compact.events![0], { ...original.events[0], replacement: { ...replacement, source: { via: 'copy' } } })
  assert.deepEqual(restoreView(compact).events, original.events)
  original.logMessages[0].cause.uid = 'runner2'
  assert.deepEqual(packBoard(original).events, original.events)
})

test('counted events keep their own disclosures when either captions or earlier events disappear', () => {
  const cause = { kind: 'card', id: 'jailbreak', uid: 'event1', playAt: 1 } as const
  const original = {
    ...samples.frame('opening').runner, logCount: 81, log: [], logMessages: [], eventCount: 3,
    events: [
      { kind: 'play', side: 'runner', id: cause.id, uid: cause.uid, at: 1 },
      { kind: 'draw', side: 'runner', count: 1, source: cause.id, at: 2, cause },
      { kind: 'trash', side: 'corp', role: 'result', owner: 2, at: 3, cause: { kind: 'entry', at: 2 } },
    ],
  } satisfies import('../../types.ts').View
  const board = { ...packBoard(original), actions: [] }
  checkStoredBoard(board)
  assert.ok(view(board, positionBudget(playbackVersion)))
  assert.ok(!('source' in board.events![1]))
  assert.ok(!('owner' in board.events![2]))
  assert.deepEqual(restoreView(structuredClone(board)).events, original.events)
  // A still-visible play must match even though its caption is long gone.
  assert.throws(() => checkStoredBoard({ ...board,
    events: [{ ...board.events![0], uid: 'event2' }, ...board.events!.slice(1)] }))
  const line = event(msg('Card ability'))
  const clipped = { ...board, logCount: 3, logMessages: [compactLog(line), compactLog({ ...line, cause }), compactLog(line)],
    events: board.events!.slice(1) }
  checkStoredBoard(clipped)
  assert.ok(view(clipped, positionBudget(playbackVersion)))
  assert.deepEqual(restoreView(structuredClone(clipped)).events, original.events.slice(1))
  // These rows cannot borrow the caption's cause when their own is missing.
  assert.throws(() => restoreView({ ...clipped, events: [{ ...clipped.events[0], cause: undefined }] }), /source link/)
  for (const eventCount of [1, -1, 2.5, '3', null]) {
    assert.throws(() => checkStoredBoard({ ...clipped, eventCount }))
    assert.equal(view({ ...clipped, eventCount }, positionBudget(playbackVersion)), false)
  }
})

test('replay links identify the exact play and winning award even with no captions', () => {
  const play = { kind: 'play', side: 'runner', at: 0, id: 'deep_dive' } as const
  const cause = { kind: 'card', id: play.id, uid: 'copy2', playEvent: 12 } as const
  const original = {
    ...samples.frame('opening').runner, logCount: 0, log: [], logMessages: [], eventCount: 14,
    events: [
      { ...play, uid: 'copy1' }, { ...play, uid: 'copy2' },
      { kind: 'effect', at: 0, type: 'payment', cause },
      { kind: 'steal', at: 0, side: 'runner', id: 'offworld_office', cause: { kind: 'event', event: 13 } },
    ],
    boardReceipts: [{ kind: 'clickCost', side: 'runner', amount: -1, event: 12, at: 0 }],
    agendaWin: { source: 'offworld_office', previous: 5, event: 14 },
    winner: 'runner', resultCause: { kind: 'event', event: 14 },
  } satisfies import('../../types.ts').View
  const board = { ...packBoard(original), actions: [] }
  for (const events of [board.events!, board.events!.slice(2), []]) {
    const tail = { ...board, events }
    checkStoredBoard(tail)
    assert.ok(view(tail, positionBudget(playbackVersion)))
    const read = restoreView(structuredClone(tail))
    assert.deepEqual(read.events, events)
    assert.deepEqual(read.agendaWin, original.agendaWin)
    assert.deepEqual(read.resultCause, original.resultCause)
  }
  const patchCause = (cause: unknown) => ({ events: board.events!.map(e => e.kind === 'effect' ? { ...e, cause } : e) })
  for (const patch of [
    { eventCount: undefined }, { winner: 'corp' }, { agendaWin: { ...original.agendaWin, event: 13 } },
    { resultCause: { kind: 'event', event: 13 } }, { resultCause: { kind: 'event', event: 15 } },
    { boardReceipts: [{ ...original.boardReceipts[0], event: 15 }] },
    patchCause({ kind: 'event', event: 0 }), patchCause({ kind: 'event', event: 13 }),
    patchCause({ kind: 'event', event: 14 }), patchCause({ ...cause, playEvent: 11 }),
    patchCause({ ...cause, uid: undefined }), patchCause({ kind: 'hidden', playEvent: 12 }),
    patchCause({ kind: 'sources', sources: [{ ...cause, playEvent: 14 }, { kind: 'hidden' }] }),
  ]) {
    const invalid = { ...board, ...patch }
    assert.throws(() => checkStoredBoard(invalid))
    assert.equal(view(invalid, positionBudget(playbackVersion)), false)
  }
})

test('event-owned payments cannot borrow a visible caption when their real source is clipped or hidden', () => {
  const cause = { kind: 'card', id: 'cezve', uid: 'rig1' } as const
  const caption = { ...event(msg('Cost')), cause }
  const original = {
    ...samples.frame('opening').runner, log: [caption.raw], logMessages: [caption], logCount: 1, eventCount: 4,
    events: [{ kind: 'effect', type: 'payment', at: 1, cause }],
    resources: [{
      kind: 'credits', side: 'runner', amount: -1, owner: 1, cause: { kind: 'event', event: 4 }, fundingEvent: 3,
      sourceId: cause.id, source: 'Cezve', sourceMessage: cardAlias('Cezve'),
    }],
  } satisfies import('../../types.ts').View
  const compact = { ...packBoard(original), actions: [] }
  assert.equal(compact.resources![0].sourceId, undefined)
  const noCaption = restoreView({ ...structuredClone(compact), logMessages: [] })
  assert.equal(noCaption.resources![0].sourceUid, undefined)
  assert.deepEqual(noCaption.resources, original.resources)
  const clipped = { ...packBoard({ ...original, events: [] }), actions: [] }
  checkStoredBoard(clipped)
  assert.equal(clipped.resources![0].sourceId, cause.id)
  assert.throws(() => restoreView({ ...structuredClone(compact), events: [] }), /source link/)
  const hidden = { ...original.events[0], cause: { kind: 'hidden' } } as const
  assert.throws(() => restoreView({ ...structuredClone(compact), events: [hidden] }), /source link/)
  // A public run can pay an anonymous access fee. Its invocation is
  // independent of the fee's owner and never supplies the hidden print.
  const action = { kind: 'play', key: 'public-run-key', id: 'jailbreak', uid: 'run1' } as const
  const fee = { ...original.resources[0], action, sourceId: undefined, source: 'Access', sourceMessage: msg('Access') }
  const anonymous = { ...packBoard({ ...original, events: [hidden], resources: [fee] }), actions: [] }
  checkStoredBoard(anonymous)
  const read = restoreView(structuredClone(anonymous)).resources![0]
  assert.deepEqual(read.action, action)
  assert.equal(read.sourceId, undefined)
  assert.equal(read.sourceUid, undefined)
  assert.throws(() => restoreView({ ...structuredClone(anonymous),
    resources: [{ ...anonymous.resources![0], via: 'copy' }] }), /source link/)
  for (const fundingEvent of [4, 5]) {
    const invalid = { ...compact, resources: [{ ...compact.resources![0], fundingEvent }] }
    assert.throws(() => checkStoredBoard(invalid))
    assert.equal(view(invalid, positionBudget(playbackVersion)), false)
  }
})

test('a joint cost discloses individual public copies but at most one anonymous source', () => {
  const known = { kind: 'card', id: 'fransofia_ward', uid: 'copy1' } as const
  const hidden = { kind: 'hidden' } as const
  const cause = { kind: 'sources' as const, sources: [known, hidden] }
  const saved = compactLog({ ...event(msg('Cost')), cause })
  assert.deepEqual(restoreLog(saved).cause, cause)
  for (const sources of [
    [known, hidden, hidden], [known, { ...hidden, uid: 'secret' }],
    [known, { ...known, face: 99 }], [known, cause], [known],
  ]) assert.throws(() => restoreLog({ ...saved, cause: { ...cause, sources } }))
})

test('queued choices keep their identity and price while regenerating display text on read', () => {
  const action = samples.frame('opening').corp.actions[0]
  action.breakQuote = {
    ice: 'ice', eligible: [1], max: 1, boost: 0, price: 1, per: 1,
    otherCost: 'Trash a card', otherCostMessage: msg('Trash a card'),
  }
  const saved = JSON.parse(JSON.stringify(compactAction(action)))
  assert.equal(saved.breakQuote.otherCost, undefined)
  assert.throws(() => restoreAction({ ...saved, label: 'Different action' }))
  assert.throws(() => restoreAction({ ...saved, labelMessage: undefined }))
  assert.deepEqual(restoreAction(saved), action)
  assert.throws(() => compactAction({ ...action, label: 'Different action' }))
})

test('Native debits require distinct identities and cannot acquire a private copy from a nearby caption', () => {
  const caption = { ...event(msg('Draw a card')), cause: { kind: 'card', id: 'sure_gamble', uid: 'private-slot' } as const }
  const change = { side: 'runner', kind: 'credits', amount: -1, reason: 'paid',
    sourceId: 'sure_gamble', source: 'Sure Gamble', sourceMessage: cardAlias('Sure Gamble'), owner: 1 } as const
  const first = { ...change, transactionId: 'PAYMENT_DEBIT_A' }
  const next = { ...change, transactionId: 'PAYMENT_DEBIT_B' }
  const board = { ...samples.frame('opening').runner, logCount: 1, log: [caption.raw], logMessages: [caption],
    eventCount: 0, events: [], resources: [first, next] }
  const valid = (resources: unknown[]) => view({ ...board, resources }, positionBudget())
  assert.ok(valid([first, next]))
  assert.ok(!valid([first, first]))
  assert.ok(!valid([change, next]))
  const compact = JSON.parse(JSON.stringify(compactView(board)))
  assert.equal(compact.resources[0].sourceId, change.sourceId)
  assert.deepEqual(restoreView(structuredClone(compact)).resources, board.resources)
  delete compact.resources[0].sourceId
  compact.resources[0].via = 'copy'
  assert.throws(() => restoreView(compact), /Invalid recorded source link/)
})
