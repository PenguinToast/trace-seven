import assert from 'node:assert/strict'
import test from 'node:test'
import { dimensions } from '../neural/encode2.ts'
import { hostedEnd, probe, scenarios } from './run_end_probe.ts'

function sample(name: keyof typeof scenarios) {
  const rows = probe(scenarios[name])
  const steps = rows.filter(r => r.type === 'step'), end = rows.at(-1)!
  assert.equal(end.type, 'end')
  const orders = steps.filter(s => s.actions[0].trigger === 'runEnd')
  const starts = steps.filter(s => s.phase === 'initiation' && s.side === 'runner' && s.actions[s.choice].kind === 'continue')
  return { steps, orders, starts, last: steps.at(-1)!, end }
}

// The oracle's ordinary "other" list identifies the event. Its public
// counters also go to the policy, independently of the old run's credits.
function eventCredits(row: ReturnType<typeof sample>['last']) {
  const words = row.tensor!
  const start = 4 + dimensions.state
  for (let i = start; i < start + dimensions.board * words[0]; i += dimensions.board)
    if (words[i + 1] === 12) return words[i + 8]
  throw Error('Missing Runner play-area row')
}

test('Both Runner listeners return before the Corp tags, even if AMAZE was trashed', () => {
  for (const [name, balance, payout] of [['active', 3, 3], ['persistent', 0, 3], ['locked', 1, 2]] as const) {
    const { orders, starts, last, end } = sample(name)
    assert.deepEqual(starts.map(r => r.view.run?.server), ['rd', 'remote1'])
    assert.deepEqual(orders.map(r => r.actions.map(a => a.card)), [
      ['runner.identity', 'rig.0', 'runner.other.0'], ['runner.identity', 'rig.0'],
    ])
    const restored = orders[1]
    assert.equal(restored.view.run?.phase, 'run-end')
    assert.equal(restored.view.run?.server, 'rd')
    assert.equal(restored.view.run?.credits, 0)
    assert.equal(restored.view.runner.tags, 0)
    assert.equal(eventCredits(restored), balance)
    assert.equal(end.state.corp.discard.includes('amaze_amusements'), name === 'persistent')
    assert.equal(last.view.run, undefined)
    assert.equal(last.view.runner.tags, 2)
    assert.equal(last.view.runner.credits, payout)
    const [program] = last.view.rig
    assert.ok('id' in program && program.id === 'conduit')
    assert.deepEqual('counters' in program && program.counters, { virus: 1 })
    assert.deepEqual(last.view.runner.discard, [scenarios[name].event])
  }
})

test('Hosting rezzed AMAZE before an agenda steal leaves no persistent tag effect', () => {
  const steps = hostedEnd().filter(r => r.type === 'step')
  const [host, steal] = steps.filter(r => r.phase === 'access')
  assert.deepEqual(JSON.parse(JSON.stringify(host.view.focus)), { id: 'amaze_amusements', rezzed: true })
  assert.equal(host.actions[host.choice].accessSource, 'cupellation')
  assert.equal(steal.view.run?.server, host.view.run?.server)
  assert.equal(steal.actions[steal.choice].access, 'steal')
  const last = steps.at(-1)!
  assert.equal(last.phase, 'response')
  assert.equal(last.view.run, undefined)
  assert.deepEqual(JSON.parse(JSON.stringify(last.view.rig)), [{ id: 'cupellation', hosted: [{ id: 'amaze_amusements' }] }])
  assert.deepEqual(last.state.runner.scored, ['offworld_office'])
  assert.equal(last.view.runner.tags, 0)
})

test('One pending listener sees the current balance after the second run, with no duplicate offer', () => {
  for (const [name, remaining] of [['zahyaFirst', 6], ['conduitFirst', 3]] as const) {
    const { starts, steps } = sample(name)
    const pending = steps.filter(s => s.step > starts[1].step && s.view.run?.phase === 'run-end')
    assert.equal(pending.length, 1)
    assert.equal(eventCredits(pending[0]), remaining)
    assert.equal(pending[0].view.run?.server, 'rd')
  }
  const declined = sample('decline')
  assert.equal(declined.starts.length, 1)
  assert.equal(declined.end.state.runner.tags, 2)
})

test('A winning steal inside Trick Shot ends the game before returning to Zahya and Conduit', () => {
  const { orders, last, end } = sample('victory')
  assert.equal(orders.length, 1)
  assert.equal(last.view.run?.server, 'remote1')
  assert.equal(last.actions[last.choice].access, 'steal')
  assert.deepEqual(end.state.runner.scored, ['offworld_office', 'orbital_superiority', 'send_a_message'])
  assert.equal(end.winner, 'runner')
  assert.equal(end.winCondition, 'points')
})

test('Arissana can trash Mayfly before or after the retry, which bypasses only the last ice', () => {
  for (const name of ['retry', 'inner', 'trashFirst', 'skip'] as const) {
    const { starts, orders, steps, last } = sample(name)
    assert.deepEqual(orders[0].actions.map(a => a.card), ['runner.other.0', 'runner.identity'])
    assert.equal(starts.length, name === 'skip' ? 1 : 2)
    if (name !== 'skip') {
      const retry = starts[1]
      assert.equal(retry.view.rig.length, name === 'trashFirst' ? 0 : 1)
      const child = steps.filter(r => r.step > retry.step)
      assert.equal(child.some(s => s.phase === 'encounter-ice'), name === 'inner')
      assert.equal(child.some(s => s.phase === 'approach-server'), name !== 'inner')
    }
    assert.deepEqual(last.view.runner.discard, ['mayfly', 'always_have_a_backup_plan'])
    assert.deepEqual(last.view.rig, [])
  }
})
