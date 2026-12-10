import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { checkPuzzle } from '../../server/puzzleValidation.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { puzzleChoice, puzzlePlan, puzzleReply } from '../../server/puzzleMoves.ts'

test('A solution identifies the intended copy independently of captions, button order and puzzle seed', () => {
  const p = puzzles.find(p => p.id === 'pocket-change')!
  const [v] = puzzleSolution({ ...p, id: 'another-pocket' }).views
  const actions = [...v.actions].reverse().map(a => ({ ...a, label: '', labelMessage: undefined }))
  const step = p.moves[0]
  const { action } = puzzleChoice({ ...v, actions }, step, p.id)
  assert.equal(action.card, v.corp.discard[0].uid)
  assert.notEqual(action.card, v.corp.hand[0].uid)
  assert.throws(() => puzzleChoice(v, { kind: 'play', card: { id: 'petty_cash' }, actor: 'corp', credits: 3 }, p.id),
    /archives\.1/)
  const duplicate = { ...action, key: 'another-button' }
  assert.throws(() => puzzleChoice({ ...v, actions: [...actions, duplicate] }, step, p.id), /Ambiguous move/)
})

test('Every demonstration plays legal moves to a win and only shows the solving seat', () => {
  assert.equal(new Set(puzzles.map(p => p.id)).size, puzzles.length)
  for (const puzzle of puzzles) checkPuzzle(puzzle)
  for (const p of puzzles) for (let line = 0; line <= (p.alternatives?.length ?? 0); line++) {
    const tape = puzzleSolution(p, line)
    assert.equal(tape.views[0].winner, undefined, p.id)
    assert.equal(tape.views.at(-1)?.winner, p.side, p.id)
    assert.equal(tape.decisions.length, tape.views.length)
    const recording = playbackTape(tape)
    const restored = restorePlayback(JSON.parse(JSON.stringify(recording)))
    assert.equal(restored.views.at(-1)?.winner, p.side, p.id)
    assert.equal(restored.views.length, tape.views.length, p.id)
    if (p.id === 'cold-call') {
      const remembered = restored.views.map(v => v.servers.flatMap(s => s.root).some(f =>
        !f.id && f.seenId === 'manegarm_skunkworks'))
      assert.equal(remembered[0], false)
      assert.ok(remembered.includes(true))
    }
    for (const { move } of recording.steps) {
      assert.notEqual(move.kind, 'legacy', p.id)
      if (move.kind !== 'opening' && move.actor !== p.side)
        assert.deepEqual(move, { kind: 'private', actor: move.actor }, p.id)
    }
    for (const [i, v] of tape.views.entries()) {
      assert.equal(v.side, p.side)
      if (p.side === 'runner') for (const server of v.servers) {
        for (const f of [...server.ice, ...server.root]) {
          if (f.id && !f.rezzed && !f.facedown && cards[f.id].type !== 'agenda')
            assert.ok(registry[f.id].faceup, p.id + ' shows an unrezzed ' + f.id + ' at step ' + i)
        }
      }
      if (v.decision && v.decision !== p.side && !v.winner) {
        assert.equal(tape.decisions[i + 1], v.decision + ' decision')
        assert.deepEqual(v.actions, [])
      }
    }
  }
})

test('Every opponent plan needs distinct, playable replies and a winning continuation', () => {
  const p = puzzles.find(p => p.id === 'match-point')!
  const line = p.alternatives![0]
  const [first, second] = line.replies!
  const validate = (replies: unknown[], moves = line.moves) => checkPuzzle({ ...p, alternatives: [{ replies, moves }] })
  assert.throws(() => validate([first, first]), /duplicate action window/)
  assert.throws(() => validate([...p.replies!].reverse()), /duplicate opponent plan/)
  assert.throws(() => validate([{ ...first, move: p.moves[0] }]), /Expected a decision by runner/)
  assert.throws(() => validate([first, { ...second, move: { ...second.move, server: 'remote9' } }]), /reply 2 · Unknown move/)
  assert.throws(() => validate([first, second, { ...first, clicks: 6 }]), /Unplayed reply/)
  assert.throws(() => validate([first, second], p.moves), /Invalid solution|Unknown move/)
  assert.throws(() => validate([second]), /first reply window/)
  for (const rule of [{ grip: 'unity' }, { ice: 1 }, { rigMissing: 'akhet' }, { facedownArchives: -1 }])
    assert.throws(() => checkPuzzle({ ...p, preferWhen: [rule] }), /preferWhen/)
  // Both demonstrations have two ice. A preference that always picks
  // Cleaver there makes the advertised Unity continuation unreachable.
  assert.throws(() => checkPuzzle({ ...p, preferWhen: [{ server: 'remote1', ice: 2 }] }), /Unreachable opponent plan/)
})

test('A missing breaker permits the other plan, and a failed install cannot force a follow-up run', () => {
  const p = puzzles.find(p => p.id === 'match-point')!
  const plan = puzzlePlan(p, 1)
  for (const hand of [['cleaver'], []]) {
    const position = { ...p, runner: { ...p.runner, hand } }
    const { corp, runner } = puzzleDecks(position)
    const g = new Match(puzzleSeed(p), corp, runner, undefined, position)
    for (const kind of ['advance', 'end-turn'])
      g.apply('corp', g.project('corp').actions.find(a => a.kind === kind)!.key)
    const memory = {}
    const view = g.project('runner')
    const key = puzzleReply(view, plan, memory)
    if (hand.length) {
      assert.equal(view.actions.find(a => a.key === key)?.id, 'cleaver')
    } else {
      assert.equal(key, undefined)
      g.apply('runner', view.actions.find(a => a.kind === 'credit')!.key)
      const next = g.project('runner')
      assert.ok(next.actions.some(a => a.kind === 'run' && a.server === 'remote1'))
      assert.equal(puzzleReply(next, plan, memory), undefined)
    }
  }
})
