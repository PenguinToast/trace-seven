import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { msg } from '../../engine/messages.ts'
import { archivePlaybackWriter, packBoard, playbackBoard } from '../../engine/playback.ts'
import { archiveBoards } from '../../engine/playbackBoard.ts'
import { maxReplayBytes } from '../../protocol.ts'

const opening = () => new Match('replay-size', decks['starter-corp'], decks['starter-runner']).project('corp')
const bytes = (value: unknown) => Buffer.byteLength(JSON.stringify(value))

test('immutable replay projections strip live controls and stay local to one reader', () => {
  const live = opening()
  live.corp.identityAbility = { caption: 'Private action', clickCost: 1 }
  live.focus = { uid: 'host', selected: true, hosted: [{ uid: 'child', selected: true }] }
  live.servers[0].root = [live.focus]
  const original = playbackBoard(live)
  const view = structuredClone(live)
  const reader = archiveBoards()
  const first = reader.project(view)
  const next = reader.project({ ...view, turn: view.turn + 1 })
  assert.deepEqual(first, original)
  assert.ok(!('actions' in first) && !('identityAbility' in first.corp))
  assert.ok(!('selected' in first.focus!) && !('selected' in first.servers[0].root[0].hosted![0]))
  assert.equal(first.corp, next.corp)
  assert.equal(first.servers, next.servers)
  assert.notEqual(first.servers, archiveBoards().project(view).servers)

  live.focus.hosted![0].id = 'revealed'
  assert.equal(playbackBoard(live).focus!.hosted![0].id, 'revealed')
  assert.equal(original.focus!.hosted![0].id, undefined)
})

test('expanded replay size matches UTF-8 JSON across shared and changed fields', () => {
  const { size } = archiveBoards()
  const identity = { title: '牌🎴"\n', counters: { power: 12 } }
  const corp = { identity, hand: [], goal: 7, unused: undefined }
  const events = [null, { message: 'これはテスト' }, false, true, -0, 1e-8, undefined]
  for (const board of [{}, { corp, events }, { corp, events: events.slice(1), actions: [1] },
    { corp: { ...corp, hand: [identity] }, events, reason: undefined, '🀄': '漢'.repeat(300) }])
    assert.equal(size(board), bytes({ ...board, actions: [] }))
})

test('archive writer enforces separate limits on expanded boards and encoded moves', () => {
  const writer = () => archivePlaybackWriter({ version: 'test', branch: 0, perspective: 'corp' }, () => Error('too large'))
  const board = packBoard(opening())
  const message = msg('牌'.repeat(8192))

  // Tiny deltas still charge the entire unchanged board on every step.
  const expanded = writer()
  const large = { ...board, logMessages: Array(43).fill({ kind: 'other', message }) }
  const positions = Math.floor(maxReplayBytes / bytes({ ...large, actions: [] }))
  const repeat = () => expanded.append({ kind: 'credit', actor: 'corp' }, () => large)
  expanded.append({ kind: 'opening' }, () => large)
  for (let i = 1; i < positions; i++) repeat()
  assert.ok(bytes(expanded.tape) < maxReplayBytes / 16)
  assert.throws(repeat, /too large/)

  // Large legacy captions can instead fill the wire budget first.
  const encoded = writer()
  const overhead = 1024 + bytes(encoded.tape)
  encoded.append({ kind: 'opening' }, () => board)
  const move = { kind: 'legacy', actor: 'corp', message } as const
  const remaining = maxReplayBytes - overhead - bytes(encoded.tape.steps[0]) - 1
  const moves = Math.floor(remaining / (bytes({ move, board: {} }) + 1))
  assert.ok((moves + 2) * bytes({ ...board, actions: [] }) < maxReplayBytes)
  for (let i = 0; i < moves; i++) encoded.append(move, () => board)
  assert.throws(() => encoded.append(move, () => board), /too large/)
})
