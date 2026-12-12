import assert from 'node:assert/strict'
import test from 'node:test'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { authorCardCounts } from '../../puzzles/author.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import { blank } from '../../puzzles/starters.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { puzzleOptions } from '../../server/puzzleMoves.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { validateDraft } from '../../server/puzzleValidation.ts'
import type { View } from '../../types.ts'

test('Starting trojans belong to the Runner and a recorded break spends the chosen copy’s counter', () => {
  const puzzle = blank('runner', s => s)
  puzzle.servers = [
    { id: 'hq', ice: [{ id: 'palisade', rezzed: false, hosted: ['botulus'] }] },
    { id: 'remote1', root: ['offworld_office'], ice: [{ id: 'palisade', hosted: [
      'hush', { id: 'botulus', counters: { virus: 1 } }, { id: 'botulus', counters: { virus: 2 } },
    ] }] },
  ]
  const decks = puzzleDecks(puzzle)
  assert.equal(decks.runner.cards.botulus, 3)
  assert.equal(decks.corp.cards.botulus, undefined)
  assert.deepEqual(authorCardCounts(puzzle), { installed: 7, total: 9 })
  const ice = (v: View, site: string) => v.servers.find(s => s.id === site)!.ice[0]
  const counters = (v: View) => ice(v, 'remote1').hosted!.slice(1).map(c => c.counters?.virus)
  const mode = 'record'
  let board = puzzleAuthorPlay({ puzzle, mode })
  assert.equal(board.view.rig.length, 0)
  assert.equal(board.view.runner.memory, 4)
  assert.equal(ice(board.view, 'hq').id, undefined)
  assert.equal(ice(board.view, 'hq').hosted![0].id, 'botulus')
  // Setup does not grant an install counter. Hush still blanks Palisade's remote bonus.
  assert.equal(ice(board.view, 'hq').hosted![0].counters, undefined)
  assert.equal(ice(board.view, 'remote1').strength, 2)
  for (const kind of ['run', 'break', 'approach', 'steal']) {
    const option = puzzleOptions(board.view).find(({ move }) => move.kind === kind &&
      (move.kind !== 'run' || move.server === 'remote1') &&
      (move.kind !== 'break' || move.breaker && 'uid' in move.breaker && move.breaker.uid === 'remote1.ice.1.hosted.3'))
    assert(option, kind)
    board = puzzleAuthorPlay({ puzzle, mode, moves: board.moves, action: { key: option.action.key } })
    assert(!board.error)
  }
  assert(board.verified)
  const saved = validateDraft({ ...puzzle, moves: board.moves })
  const tape = restorePlayback(playbackTape(puzzleSolution(saved)))
  assert.deepEqual(counters(tape.views[0]), [1, 2])
  assert.deepEqual(counters(tape.views.at(-1)!), [1, 1])
  assert.equal(tape.views.at(-1)?.winner, 'runner')
  assert(tape.views.every(v => !ice(v, 'hq').id))
})

test('Nested programs are active while held copies stay out of memory and respect face visibility', () => {
  const puzzle = blank('runner', s => s)
  puzzle.servers = [{ id: 'remote1', root: ['offworld_office'], ice: ['tithe'] }]
  puzzle.rig = [
    { id: 'muse', hosted: [{ id: 'matryoshka', hosted: ['matryoshka', { id: 'matryoshka', faceup: false }] }] },
    { id: 'detente', hosted: ['hedge_fund'] },
    { id: 'read_write_share', hosted: ['cleaver'] },
  ]
  const decks = puzzleDecks(puzzle)
  assert.equal(decks.corp.cards.hedge_fund, 1)
  assert.equal(decks.runner.cards.matryoshka, 3)
  assert.deepEqual(authorCardCounts(puzzle), { installed: 6, total: 12 })
  const dolls = (v: View) => v.rig[0].hosted![0].hosted!
  const corp = puzzleAuthorPlay({ puzzle: { ...puzzle, side: 'corp', target: { kind: 'score' } }, mode: 'preview' }).view
  assert.equal(corp.runner.memory, 5)
  assert.deepEqual(dolls(corp).map(c => c.id), ['matryoshka', undefined])
  assert.equal(corp.rig[1].hosted![0].id, 'hedge_fund')
  assert.equal(corp.rig[2].hosted![0].id, undefined)
  puzzle.moves = [
    { actor: 'runner', kind: 'run', server: 'remote1' },
    { actor: 'runner', kind: 'ability', credits: 2, mode: 'break', source: { id: 'matryoshka' } },
    { actor: 'runner', kind: 'subroutine', effect: 'break', ice: { id: 'tithe' }, index: 0 },
    { actor: 'runner', kind: 'subroutine', effect: 'break', ice: { id: 'tithe' }, index: 1 },
    { actor: 'runner', kind: 'approach', server: 'remote1' },
    { actor: 'runner', kind: 'steal', card: { id: 'offworld_office' }, credits: 0 },
  ]
  assert(puzzleAuthorPlay({ puzzle, mode: 'record' }).verified)
  const tape = restorePlayback(playbackTape(puzzleSolution(validateDraft(puzzle))))
  const start = tape.views[0]
  assert.equal(start.rig[2].hosted![0].id, 'cleaver')
  assert.equal(start.rig[0].hosted![0].hostedState, 'installed')
  assert(dolls(start).every(c => c.hostedState === 'held'))
  assert.deepEqual(dolls(start).map(c => !!c.facedown), [false, true])
  assert(dolls(tape.views.at(-1)!).every(c => c.facedown))
  assert.equal(tape.views.at(-1)?.winner, 'runner')
})

test('Starting hosts enforce their card choices, state and limits', () => {
  const puzzle = blank('corp', s => s)
  const site = (hosted: unknown[]) => ({ id: 'hq', ice: [{ id: 'palisade', hosted }] })
  for (const hosted of [['cleaver'], ['palisade'], [{ id: 'botulus', hosted: ['hush'] }], [{ id: 'botulus', counters: { virus: -1 } }]])
    assert.throws(() => validateDraft({ ...puzzle, servers: [site(hosted)] }), /Invalid puzzle/)
  assert.throws(() => validateDraft({ ...puzzle, rig: [{ id: 'cleaver', hosted: ['botulus'] }] }), /Invalid puzzle/)
  for (const host of [
    { id: 'muse', hosted: ['botulus'] },
    { id: 'muse', hosted: ['cleaver', 'unity'] },
    { id: 'asmund_pudlat', hosted: ['botulus', 'botulus'] },
    { id: 'read_write_share', hosted: [{ id: 'cleaver', faceup: true }] },
    { id: 'paules_cafe', hosted: [{ id: 'botulus', counters: { virus: 1 } }] },
    { id: 'detente', hosted: [{ id: 'palisade', hosted: ['botulus'] }] },
    { id: 'detente', hosted: [{ id: 'palisade', rezzed: true }] },
  ]) assert.throws(() => validateDraft({ ...puzzle, rig: [host] }), /Invalid puzzle/)
  const full = { ...puzzle, rig: Array(30).fill('cleaver'), servers: [site(Array(19).fill('botulus'))] }
  assert.equal(authorCardCounts(validateDraft(full)).installed, 50)
  full.servers[0].ice[0].hosted.push('hush')
  assert.throws(() => validateDraft(full), /Invalid puzzle/)
  puzzle.runner.deck = Array(99).fill('cleaver')
  puzzle.corp.deck = Array(97).fill('palisade')
  const detente = { id: 'detente', hosted: ['hedge_fund'] }
  puzzle.rig = [detente]
  assert.deepEqual(authorCardCounts(validateDraft(puzzle)), { installed: 1, total: 200 })
  detente.hosted.push('tithe')
  assert.throws(() => validateDraft(puzzle), /Invalid puzzle/)
})
