import test from 'node:test'
import assert from 'node:assert/strict'
import { english } from '../../engine/messages.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import { puzzleOptions } from '../../puzzles/moves.ts'
import { puzzleSelection, replyOption } from '../../puzzles/recording.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import type { View } from '../../types.ts'

function picks(v: View) {
  const copies = v.actions.filter(a => a.archives && a.id === 'hedge_fund')
  assert.equal(copies.length, 2)
  assert.ok(v.archivesQuote)
  return {
    quote: v.archivesQuote,
    picks: [{ key: copies[0].key }, { key: copies[1].key, source: v.rig.find(c => c.id === 'cupellation')!.uid }],
  }
}

test('Authored Archives picks preserve copy and cost across seeds and record only actual solver moves', () => {
  const puzzle = sample('runner', s => s)
  puzzle.corp.discard = ['hedge_fund', 'hedge_fund', 'ice_wall']
  puzzle.rig = ['cupellation']
  puzzle.runner.credits = 10
  const mode = 'record'
  let start = puzzleAuthorPlay({ puzzle, mode, moves: [{ kind: 'run', actor: 'runner', server: 'archives' }] })
  if (!start.view.actions.some(a => a.archives))
    start = puzzleAuthorPlay({
      puzzle,
      mode,
      moves: start.moves,
      action: { key: start.view.actions.find(a => a.kind === 'continue')!.key },
    })
  const v = start.view,
    archives = picks(v),
    key = archives.picks[0].key
  const options = puzzleOptions(v).map(({ action, move }) => ({ key: action.key, move }))
  const reply = puzzleSelection(v, key, { archives }, options)!
  assert.ok(reply.bundle && 'archives' in reply.bundle)
  assert.match(english(replyOption(reply, v, key).caption), /Hedge Fund #1.*Cupellation.*Hedge Fund #2.*1 credit/)
  const other = puzzleAuthorPlay({ puzzle: { ...puzzle, id: 'other-seed' }, mode, moves: start.moves }).view
  const expected = picks(other),
    first = other.actions.find(a => a.key === expected.picks[0].key)!
  assert.deepEqual(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), { archives: expected })
  reply.bundle.archives[0].source = reply.bundle.archives[1].source
  assert.equal(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), undefined)
  delete reply.bundle.archives[0].source
  reply.bundle.archives[1].tools[0].price = 0
  assert.equal(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), undefined)
  const done = puzzleAuthorPlay({ puzzle, mode, moves: start.moves, action: { key, plan: { archives } } })
  assert.ok(done.moves.length >= start.moves.length + 3)
  assert.ok(done.moves.every(m => !m.bundle || !('archives' in m.bundle)))
  const resumed = puzzleAuthorPlay({ puzzle, mode, moves: done.moves })
  assert.equal(resumed.validCount, done.moves.length)
  assert.equal(resumed.view.runner.credits, 9)
  assert.equal(
    resumed.view.rig.find(c => c.id === 'cupellation')!.hosted![0].uid,
    v.actions.find(a => a.key === archives.picks[1].key)!.card,
  )
})
