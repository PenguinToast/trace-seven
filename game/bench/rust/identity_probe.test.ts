import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './identity_probe.ts'

function paired(pool: 'standard' | 'varied', round: number, reactions = false) {
  const [basic, direct] = probe(pool, round, true, reactions)
  assert.ok(!basic.direct && direct.direct)
  // Same registrations, chance tape, menus and actor tensors up to play.
  const at = basic.starts[0] + 1
  assert.deepEqual(direct.rows.slice(0, at), basic.rows.slice(0, at))
  const a = basic.rows[at], b = direct.rows[at]
  assert.ok(a.type === 'step' && b.type === 'step' && a.tensor?.length)
  assert.deepEqual(a.tensor, b.tensor)
  assert.equal(a.actions[a.choice].kind, 'run')
  assert.equal(a.actions[a.choice].server, 'rd')
  assert.equal(b.actions[b.choice].id, 'direct_access')
  const returned = direct.rows[direct.shuffle + 1]
  assert.ok(returned.type === 'step')
  assert.equal(returned.actions[returned.choice].answer, false)
  return { basic, direct }
}

test('Tao can swap on the second steal, but the first steal already counted for Epiphany', () => {
  const { basic, direct } = paired('standard', 3)
  assert.equal(basic.steals.length, 2)
  assert.equal(direct.steals.length, 2)
  assert.deepEqual(basic.offers, [1, 1, 2, 2])
  assert.deepEqual(direct.offers, [2, 2])
  assert.equal(basic.power, 1)
  assert.equal(direct.power, 0)
  for (const p of [basic, direct]) {
    const after = p.rows[p.boundary + 1]
    assert.ok(after.type === 'step')
    assert.equal(after.actions.some(a => a.kind === 'ability' && a.id === 'epiphany_analytica_nations_undivided'), !p.direct)
  }
})

test('Mercury preserves the extra access and Zahya the credit for the next run', () => {
  const mercury = paired('varied', 0), zahya = paired('varied', 2)
  for (const { basic, direct } of [mercury, zahya]) {
    assert.deepEqual(basic.offers, [1])
    assert.deepEqual(direct.offers, [2])
  }
  assert.deepEqual(mercury.basic.accesses, [2, 1])
  assert.deepEqual(mercury.direct.accesses, [1, 2])
  for (const p of [zahya.basic, zahya.direct]) {
    const before = p.rows[p.starts[1] + 1], after = p.rows[p.boundary + 1]
    assert.ok(before.type === 'step' && after.type === 'step')
    // Both earn one credit. The event costs one and delays that gain.
    assert.equal(before.state.runner.credits, p.direct ? 4 : 6)
    assert.equal(after.state.runner.credits, p.direct ? 7 : 8)
  }
})

test('Hoshiko flips at turn end even when the only access was during Direct Access', () => {
  const { basic, direct } = paired('varied', 1)
  for (const p of [basic, direct]) {
    assert.deepEqual(p.accesses, [1, 0])
    assert.equal(p.starts.length, 1)
    assert.ok(p.flipped)
    const after = p.rows[p.boundary + 1]
    assert.ok(after.type === 'step')
    assert.equal(after.state.runner.credits, p.direct ? 9 : 10)
  }
})

test('Âu Cơ gets power for the second encounter, with no credit for blanked HQ trash or damage', () => {
  const { basic, direct } = paired('varied', 6, true)
  for (const p of [basic, direct]) {
    const during = p.rows[p.starts[1] + 1], after = p.rows[p.boundary + 1]
    assert.ok(during.type === 'step' && after.type === 'step')
    // Both lines take two net damage on rez and one on each encounter.
    assert.equal(during.state.runner.discard.length - Number(p.direct), 3)
    assert.equal(after.state.runner.discard.length - Number(p.direct), 4)
    assert.equal(p.power, p.direct ? 1 : 4)
    assert.equal(p.rows.some(r => r.type === 'step' && r.phase === 'choice' &&
      r.view.focus && 'id' in r.view.focus && r.view.focus.id === 'au_co_the_gold_standard_in_clones'), !p.direct)
  }
})

test('Reality Plus misses the first tag and cannot claim the reward on a subsequent Ping', () => {
  const { basic, direct } = paired('varied', 7, true)
  for (const p of [basic, direct]) {
    const second = p.rows[p.starts[1] + 1], after = p.rows[p.boundary + 1]
    assert.ok(second.type === 'step' && after.type === 'step')
    assert.equal(second.actions[second.choice].server, 'hq')
    assert.deepEqual(second.state.runner.scored, ['tomorrows_headline'])
    assert.equal(second.state.runner.tags, 1)
    assert.equal(after.state.runner.tags, 2)
    assert.equal(second.state.corp.credits, p.direct ? 7 : 9)
    assert.equal(after.state.corp.credits, second.state.corp.credits - 2)
  }
})
