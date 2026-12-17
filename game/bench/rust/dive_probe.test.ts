import assert from 'node:assert/strict'
import test from 'node:test'
import { probe, scenarios } from './dive_probe.ts'
import { TEXT_PROFILE } from './tensor.ts'

type Probe = ReturnType<typeof probe>
function at(p: Probe, step: number) {
  const row = p.rows[step + 1]
  assert.ok(row.type === 'step' && row.step === step)
  return row
}
function move(p: Probe, step: number) {
  const row = at(p, step)
  return row.actions[row.choice]
}

test('Deep Dive reveals eight set-aside cards without a fourth run and reshuffles only the survivors', () => {
  for (const { name } of scenarios) {
    const p = probe(name, true), { play, runs, picks, accesses, boundary } = p.stats
    const h = p.rows[0], end = p.rows.at(-1)
    assert.ok(h.type === 'game' && h.tensorProfile === TEXT_PROFILE)
    assert.ok(end?.type === 'end' && end.truncated && end.step === boundary + 1)
    assert.deepEqual(runs.map(step => move(p, step).server), ['hq', 'rd', 'archives'])
    assert.equal(move(p, play).id, 'deep_dive')
    const before = at(p, play).state, after = at(p, boundary).state
    assert.ok(runs.every(step => at(p, step).state.turn === before.turn))
    assert.ok(Array.isArray(before.corp.deck) && Array.isArray(after.corp.deck))
    assert.deepEqual(at(p, picks[0]).view.corp.other, before.corp.deck.slice(0, 8))
    for (let i = play; i <= boundary; i++) {
      assert.equal(at(p, i).state.run, undefined)
      assert.ok(at(p, i).tensor?.length)
    }
    const remaining = [...before.corp.deck]
    for (const [i, step] of accesses.entries()) {
      const id = move(p, picks[i]).id!
      const access = at(p, step).view.accessing
      // Each selection creates its own non-run access, including the second.
      assert.deepEqual([access?.from, access?.id, access?.index], ['rd', id, 1])
      if (move(p, step).access !== 'leave') remaining.splice(remaining.indexOf(id), 1)
    }
    assert.deepEqual(after.corp.other, [])
    assert.deepEqual(after.runner.other, [])
    assert.deepEqual([...after.corp.deck].sort(), remaining.sort())
    assert.equal(at(p, Math.max(picks.at(-1)!, accesses.at(-1)!) + 1).chance.length, remaining.length - 1)
  }
})

test('Deep Dive keeps optional costs separate from the event and agenda steal costs', () => {
  const results = ['last-click', 'decline', 'steal-two', 'steal-cost'].map(name => {
    const p = probe(name), final = at(p, p.stats.boundary).state.runner
    return [p.stats.accesses.length, final.clicks, final.points - at(p, p.stats.play).state.runner.points]
  })
  assert.deepEqual(results, [[1, 0, 0], [1, 2, 0], [2, 1, 3], [2, 0, 3]])
  const rig = probe('rig-trash')
  assert.deepEqual(at(rig, rig.stats.play).state.rig.map(p => 'id' in p && p.id), ['simulchip'])
  const final = at(rig, rig.stats.boundary).state
  assert.equal(at(rig, rig.stats.play).state.runner.credits - final.runner.credits, 4)
  assert.ok(final.corp.discard.includes('nico_campaign'))
})

test('A previous access excludes only the chosen copy, whether it was left or trashed', () => {
  for (const [name, length] of [['leave-copy', 8], ['trash-copy', 7]] as const) {
    const p = probe(name), [first, second] = p.stats.picks
    assert.equal(move(p, first).card, 'corp.other.5')
    assert.equal(at(p, second).state.corp.other.length, length)
    const other = at(p, second).actions.filter(a => a.id === 'humanoid_resources')
    assert.deepEqual(other.map(a => a.card), ['corp.other.1'])
    assert.equal(move(p, second).card, 'corp.other.1')
    assert.deepEqual(at(p, p.stats.boundary).state.corp.discard, ['humanoid_resources'])
  }
})
