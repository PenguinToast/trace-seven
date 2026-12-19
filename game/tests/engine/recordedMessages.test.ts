import assert from 'node:assert/strict'
import test from 'node:test'
import { compactAction, compactView, restoreAction, restoreView } from '../../engine/recordedMessages.ts'
import { promoteView } from '../../engine/promoteReplay.ts'
import { cardAlias, english, msg } from '../../engine/messages.ts'
import { compactLog, concede, event, restoreLog, turn } from '../../engine/logMessages.ts'
import { packBoard } from '../../engine/playback.ts'
import { checkStoredBoard, positionBudget, view } from '../../engine/replayBoard.ts'
import { playbackVersion } from '../../protocol.ts'
import { fixture, live } from '../rulings/corpRulingsHelpers.ts'

test('stored positions drop captions without changing live views or exposing another seat’s log', () => {
  const g = fixture(true)
  live(g, 'karuna', 'hq')
  const frame = g.frame()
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

test('compact logs reproduce historical spelling and reject invalid or competing text', () => {
  const known = [
    turn(8, 'runner'), concede('corp'),
    { ...event(msg('Runner loses {0} tags', 2)), raw: 'Runner removes 2 tags' },
    { ...event(msg('Spent {0} credits from {1}', 2, cardAlias('Cezve'))), raw: 'Spent 2 from Cezve' },
    { ...event(msg('Corp places {0} advancement counters on {1}', 2, cardAlias('Ice Wall'))), raw: 'Corp places 2 advancement on Ice Wall' },
  ]
  for (const line of known) {
    const saved = compactLog(line)
    assert.ok(!('raw' in saved))
    assert.deepEqual(restoreLog(saved), line)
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
    ...fixture().frame().corp, logCount: 40, log: [caption.raw], logMessages: [caption], eventCount: undefined, events: [movement],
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
    ...fixture().frame().runner, logCount: 1, log: [line.raw], logMessages: [line], eventCount: 2,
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
    ...fixture().frame().runner, logCount: 2, log: [line.raw, line.raw], eventCount: undefined,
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
    ...fixture().frame().runner, logCount: 1, log: [line.raw], eventCount: undefined,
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
    ...fixture().frame().runner, logCount: 81, log: [], logMessages: [], eventCount: 3,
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
  const action = fixture().frame().corp.actions[0]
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
