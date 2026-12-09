import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { captureFacts } from '../../engine/observables.ts'
import {
  archiveProjection, archiveStep, convertPosition, encodePosition, expandArchive,
  readStored, replayProjection, verifyPosition,
} from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { readBoardPosition } from '../../server/positionCodec.ts'
import { deal, restoreGame, restorePosition, type Step } from '../../server/recording.ts'
import type { View } from '../../types.ts'
import { version } from '../../version.ts'

function opening(seed = 'split position') {
  const match: Match = {
    id: 'game', title: 'Table', room: 'room', spectators: true,
    at: 0, revision: 0, head: 0, branch: 0, version, seed,
    seats: {
      corp: { name: 'A', owner: 'corp', ready: true, deck: decks['starter-corp'] },
      runner: { name: 'B', owner: 'runner', ready: true, deck: decks['starter-runner'] },
    },
    memory: {}, shares: [], votes: [],
  }
  const game = deal(match)
  const { bytes } = archiveStep({ frame: game.frame(true), menu: game.menu(), build: version },
    { kind: 'opening' }, 0, undefined, game)
  const saved = readStored(bytes)
  assert.equal(saved.formatVersion, 3)
  return { match, saved }
}

test('conversion verifies the source and preserves both sides of a retained rewind fork', () => {
  const { match, saved } = opening()
  assert.throws(() => convertPosition(0, { ...saved, build: 'changed' }), /incomplete/)
  const root = convertPosition(0, saved)
  const first: Step = { rev: 0, parent: -1, side: 'corp', frame: root.bytes }
  const boardRoot = readBoardPosition(root.bytes, 0)
  const project = archiveProjection('spectator')
  assert.deepEqual(project(boardRoot.saved, boardRoot.position), root.base.boards.spectator)
  for (const [rev, kind] of [[1, 'keep'], [7, 'mulligan']] as const) {
    const game = restorePosition(root.base, match)
    game.apply('corp', game.project('corp').actions.find(a => a.kind === kind)!.key)
    const step = archiveStep({ frame: game.frame(true), menu: game.menu(), build: version },
      { kind, actor: 'corp' }, rev, root.base, game)
    const child = readStored(step.bytes)
    assert.equal(child.formatVersion, 3)
    const converted = convertPosition(rev, child, root.base)
    const row: Step = { rev, parent: 0, side: 'corp', frame: converted.bytes }
    const head = { ...match, head: rev, revision: rev }
    const { game: resumed, base } = restoreGame(head, [first, row])
    assert.equal(base.formatVersion, 4)
    assert.deepEqual(base.state, converted.base.state)
    assert.deepEqual(resumed.frame(true), game.frame(true))
    assert.throws(() => restoreGame(head, [first, { ...row, frame: step.bytes }]), /mismatch/)
    const board = readBoardPosition(row.frame, rev, boardRoot.position)
    assert.equal(board.position.state.engine, undefined)
    assert.deepEqual(project(board.saved, board.position), converted.base.boards.spectator)
    // Play can continue from either fork without reverting to the old format.
    resumed.apply('runner', resumed.project('runner').actions.find(a => a.kind === 'keep')!.key)
    const next = archiveStep({ frame: resumed.frame(true), menu: resumed.menu(), build: version },
      { kind: 'keep', actor: 'runner' }, rev + 1, base, resumed)
    const stored = readStored(next.bytes)
    assert.equal(stored.formatVersion, 4)
    assert.deepEqual(restorePosition(expandArchive(stored, rev + 1, base), match).frame(true), resumed.frame(true))
  }
})

test('a converted playback-only child cannot inherit a playable engine from its parent', () => {
  const { match, saved } = opening()
  const root = convertPosition(0, saved)
  const game = restorePosition(root.base, match)
  game.apply('corp', game.project('corp').actions.find(a => a.kind === 'keep')!.key)
  const step = archiveStep({ frame: game.frame(true) }, { kind: 'keep', actor: 'corp' }, 1, root.base, undefined, true)
  const child = convertPosition(1, readStored(step.bytes), root.base)
  const parent = expandArchive(readStored(root.bytes), 0)
  const stored = readStored(child.bytes)
  const base = expandArchive(stored, 1, parent)
  assert.deepEqual(base.boards, child.base.boards)
  assert.equal(base.state.playbackOnly, true)
  assert.equal(base.state.engine, undefined)
  assert.throws(() => restorePosition(base, match), /Missing playable state/)
})

test('split replay checks masks and metadata independently, while recovery rejects a swapped engine', () => {
  const left = convertPosition(0, opening().saved).bytes
  const right = convertPosition(0, opening('different deal').saved).bytes
  const swapped = Buffer.concat([left.subarray(0, 7 + left.readUInt32BE(3)), right.subarray(7 + right.readUInt32BE(3))])
  const { saved, position } = readBoardPosition(swapped, 0)
  assert.equal(saved.engineDelta, undefined)
  assert.equal(position.state.engine, undefined)
  const spectator = archiveProjection('spectator')
  const original = expandArchive(readStored(left), 0)
  assert.deepEqual(spectator(saved, position), original.boards.spectator)
  assert.throws(() => expandArchive(readStored(swapped), 0).boards, /incomplete/)
  for (const change of [
    { offer: 'a'.repeat(22) }, { reversible: !saved.reversible },
    { build: 'different' }, { engineHash: readStored(right).engineHash },
  ]) assert.throws(() => spectator({ ...saved, ...change }, position), /incomplete/)

  // A valid mask that gives the spectator the Corp's hand must fail the digest.
  const boards = structuredClone(original.boards)
  const publicCorp = boards.spectator!.corp as View['corp']
  publicCorp.hand = (boards.corp.corp as View['corp']).hand
  const leaked = { ...position, state: { facts: captureFacts(boards) } }
  assert.throws(() => spectator(saved, leaked), /incomplete/)
  assert.throws(() => verifyPosition({ ...original, state: { ...original.state, ...leaked.state } }, saved), /incomplete/)
})

test('conversion preserves unknown historical fields and ordered choices without exposing them in replay', () => {
  const { saved } = opening()
  const root = expandArchive(saved, 0)
  const boards = structuredClone(root.boards)
  const extra = { futureDetail: { 10: '雪\n', 2: false, '01': null, choices: ['z', 'a'] } }
  Object.assign((boards.corp.corp as View['corp']).identity, extra)
  const state = { facts: captureFacts(boards), engine: { ...root.state.engine!, ...extra } }
  const header = { ...saved, playback: { ...saved.playback, ...extra }, caption: { key: 'Opening deal', ...extra } }
  const old = readStored(encodePosition(header, 0, state))
  const { bytes } = convertPosition(0, old)
  const full = readStored(bytes)
  const base = expandArchive(full, 0)
  verifyPosition(base, full)
  assert.deepEqual(base.state, state)
  assert.deepEqual(full.playback, header.playback)
  assert.deepEqual(full.caption, header.caption)
  const board = readBoardPosition(bytes, 0)
  const replay = replayProjection('corp')(board.saved, board.position)
  assert.doesNotMatch(JSON.stringify(replay), /futureDetail/)
  const sameCaption = { key: 'Opening deal', futureDetail: { choices: ['z', 'a'], '01': null, 2: false, 10: '雪\n' } }
  verifyPosition(base, { ...full, caption: sameCaption })
  const reordered = { ...extra.futureDetail, choices: ['a', 'z'] }
  const engine = { ...state.engine, futureDetail: reordered }
  assert.throws(() => verifyPosition({ ...base, state: { ...state, engine } }, full), /incomplete/)
  const caption = { ...header.caption, futureDetail: reordered }
  assert.throws(() => archiveProjection('corp')({ ...board.saved, caption }, board.position), /incomplete/)
})
