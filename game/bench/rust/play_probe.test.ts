import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, cardLegality, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { playable, probe } from './play_probe.ts'

type Probe = ReturnType<typeof probe>

function at(p: Probe, index: number) {
  const row = p.rows[index + 1]
  assert.ok(row?.type === 'step' && row.step === index, p.id + ' step ' + index)
  return row
}

function selected(p: Probe, index: number) {
  const row = at(p, index)
  return row.actions[row.choice]
}

test('Every printed operation and event is played from a legal Open hand, including Standard bans', () => {
  const expected = Object.values(cards).filter(c => c.type === 'operation' || c.type === 'event')
  assert.deepEqual(playable, expected.map(c => c.id).sort())
  assert.ok(expected.some(c => cardLegality(c, 'standard') === 'banned'))
  for (const id of playable) {
    const p = probe(id), header = p.rows[0], end = p.rows.at(-1)
    const side = cards[id].side
    assert.equal(p.blocked, '', id)
    assert.equal(p.banned, cardLegality(cards[id], 'standard') === 'banned')
    assert.ok(header.type === 'game' && header.target === id)
    assert.ok(canPair(header.corp, header.runner))
    for (const deck of [header.corp, header.runner]) {
      assert.equal(deck.format, 'open')
      assert.deepEqual(validate(deck), [], id)
    }
    assert.ok(at(p, 0).state[side].hand.includes(id), id)
    const before = at(p, p.play), play = selected(p, p.play)
    assert.equal(before.phase, 'action', id)
    assert.equal(before.side, side)
    assert.equal(play.kind, 'play')
    assert.equal(play.id, id)
    assert.ok(play.hand !== undefined && before.view[side].hand[play.hand] === id, id)
    assert.ok(p.after > p.play && p.boundary >= p.after, id)
    for (let i = p.play + 1; i < p.after; i++) assert.notEqual(at(p, i).phase, 'action', id)
    assert.equal(at(p, p.after).phase, 'action')
    assert.equal(at(p, p.boundary).phase, 'action')
    assert.ok(end?.type === 'end' && end.truncated && !end.winner)
    assert.equal(end.step, p.boundary + 1)
  }
  assert.throws(() => probe('offworld_office'), /event or operation/)
})

test('Myōshu uses an older scored agenda and IP Enforcement spends an actual tag on a stolen agenda', () => {
  const m = probe('myoshu')
  const install = m.rows.find(row => row.type === 'step' && row.actions[row.choice].kind === 'play' &&
    row.actions[row.choice].id === 'offworld_office')
  assert.ok(install?.type === 'step')
  assert.equal(selected(m, m.score).kind, 'score')
  assert.ok(install.state.turn < at(m, m.score).state.turn)
  assert.equal(at(m, m.score).state.turn, at(m, m.play).state.turn)
  assert.equal(at(m, m.play).state.corp.credits, 10)
  assert.deepEqual(at(m, m.after).state.corp.scored, ['offworld_office', 'myoshu'])
  assert.equal(at(m, m.after).state.corp.points, 4)

  const ip = probe('ip_enforcement')
  const before = at(ip, ip.play).state, after = at(ip, ip.after).state
  assert.equal(before.runner.tags, 1)
  assert.deepEqual(before.runner.scored, ['superconducting_hub'])
  assert.equal(after.runner.tags, 0)
  assert.deepEqual(after.runner.scored, [])
  assert.ok(after.servers.some(s => s.root.some(f => 'id' in f && f.id === 'superconducting_hub')))
})

test('The Runner satisfies all three central prerequisites in one turn before Chain Reaction', () => {
  const p = probe('chain_reaction'), when = at(p, p.play)
  const runs = []
  for (let i = 0; i < p.play; i++) {
    const row = at(p, i), a = selected(p, i)
    if (a.kind !== 'run') continue
    assert.equal(row.state.turn, when.state.turn)
    assert.ok(!row.actions.some(a => a.kind === 'play' && a.id === p.id))
    runs.push(a.server)
  }
  assert.deepEqual(runs, ['hq', 'rd', 'archives'])
  assert.equal(when.state.runner.clicks, 1)
  const after = at(p, p.after).state
  assert.equal(when.state.rig.length, 1)
  assert.deepEqual(after.rig, [])
  assert.ok(after.servers.every(s => !s.ice.length && !s.root.length))
})

test('Lockdown probes include a live run and expiry, and tensor capture does not change decisions', () => {
  const p = probe('napd_cordon', true), plain = probe(p.id)
  assert.deepEqual(at(p, p.after).state.corp.other, [p.id])
  assert.equal(selected(p, p.follow).kind, 'run')
  assert.ok(p.rows.some(r => r.type === 'step' && r.actions[r.choice].access === 'steal' &&
    r.actions[r.choice].creditCost === 4))
  const end = at(p, p.boundary)
  assert.ok(end.state.turn > at(p, p.play).state.turn)
  assert.equal(end.state.runner.points, 2)
  assert.deepEqual(end.state.corp.other, [])
  assert.ok(end.state.corp.discard.includes(p.id))
  assert.equal(p.steps, plain.steps)
  for (let i = 0; i < p.steps; i++) {
    const { tensor, ...rest } = at(p, i)
    assert.ok(tensor?.length)
    assert.deepEqual(rest, at(plain, i))
  }
})

test('In the Groove waits for the real follow-up installation and both install triggers', () => {
  const p = probe('in_the_groove')
  assert.equal(p.after, p.follow)
  assert.equal(selected(p, p.follow).id, 'telework_contract')
  const order = at(p, p.follow + 1)
  assert.deepEqual(order.actions.map(a => a.id), ['telework_contract', p.id])
  assert.ok(order.actions.every(a => a.pickPurpose === 'order' && a.trigger === 'install'))
  assert.equal(selected(p, p.follow + 2).mode, 'gain-1-credit')
  assert.equal(at(p, p.boundary).state.runner.credits, at(p, p.after).state.runner.credits)
})
