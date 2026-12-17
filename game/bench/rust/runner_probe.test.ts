import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { installable, probe } from './runner_probe.ts'

test('Each registered Runner install reaches its own next decision with the card in play', () => {
  const expected = Object.values(cards).filter(c => c.side === 'runner' && c.type !== 'identity' && c.type !== 'event')
  assert.deepEqual(installable, expected.map(c => c.id).sort())
  for (const id of installable) {
    const { rows, blocked, install, next } = probe(id)
    assert.equal(blocked, '', id)
    const [game, opening] = rows
    assert.ok(game.type === 'game' && opening.type === 'step')
    assert.ok(canPair(game.corp, game.runner))
    for (const deck of [game.corp, game.runner]) assert.deepEqual(validate(deck), [])
    assert.ok(opening.state.runner.hand.includes(id), id)
    const play = rows[install + 1], after = rows[next + 1], end = rows.at(-1)!
    assert.ok(play.type === 'step' && play.side === 'runner' && play.phase === 'action', id)
    assert.equal(play.actions[play.choice].kind, 'play')
    assert.equal(play.actions[play.choice].id, id)
    assert.ok(after.type === 'step' && after.side === 'runner' && after.phase === 'action', id)
    const present = (piece: object): boolean => ('id' in piece && piece.id === id) ||
      ('hosted' in piece && Array.isArray(piece.hosted) && piece.hosted.some(present))
    const { rig, servers } = after.state
    assert.ok(rig.some(present) || servers.some(s => [...s.ice, ...s.root].some(present)), id)
    assert.ok(end.type === 'end' && end.step === next + 1 && end.truncated && !end.winner)
  }
})

test('Legal setup funds expensive installs and satisfies run prerequisites reproducibly', () => {
  const orca = probe('orca')
  assert.equal(orca.credits, 5)
  const play = orca.rows[orca.install + 1]
  assert.ok(play.type === 'step' && play.state.turn > 1 && play.view.runner.credits === cards.orca.cost)
  const bomb = probe('time_bomb')
  assert.ok(bomb.central)
  const run = bomb.rows.find(r => r.type === 'step' && r.actions[r.choice].kind === 'run')
  assert.ok(run?.type === 'step' && run.step < bomb.install)
  assert.equal(run.actions[run.choice].server, 'archives')
  assert.ok(!run.actions.some(a => a.kind === 'play' && a.id === 'time_bomb'))
  assert.deepEqual(probe('orca'), orca)
  assert.throws(() => probe('sure_gamble'), /installable Runner card/)
})
