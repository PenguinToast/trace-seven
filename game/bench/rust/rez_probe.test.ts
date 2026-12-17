import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { probe, rezzable } from './rez_probe.ts'

function exercise(id: string, tensors = false) {
  const result = probe(id, tensors)
  assert.equal(result.blocked, '', id)
  const header = result.rows[0], end = result.rows.at(-1)!
  const steps = result.rows.filter(r => r.type === 'step')
  assert.ok(header.type === 'game' && header.target === id)
  assert.ok(end.type === 'end' && end.truncated && !end.winner && end.step === steps.length, id)
  assert.equal(result.next, steps.length - 1)
  assert.ok(steps[result.next].actions.length > 1 && steps[result.next].phase !== 'choice', id)
  return { ...result, header, steps }
}

test('Every printed Corp asset, upgrade and ice can legally install, rez and reach a live decision in Open', () => {
  const expected = Object.values(cards).filter(c => c.side === 'corp' && !['identity', 'agenda', 'operation'].includes(c.type))
  assert.deepEqual(rezzable, expected.map(c => c.id).sort())
  for (const id of rezzable) {
    const { header, steps, install, rez, revealed, settled, next } = exercise(id)
    assert.ok(canPair(header.corp, header.runner), id)
    let copies = 0
    for (const seat of ['corp', 'runner'] as const) {
      const deck = header[seat], opening = steps[0].state[seat]
      assert.equal(deck.format, 'open')
      assert.deepEqual(validate(deck), [], id)
      const registered = Object.entries(deck.cards).flatMap(([key, n]) => Array(n).fill(key))
      assert.ok(Array.isArray(opening.deck))
      assert.deepEqual([...opening.hand, ...opening.deck].sort(), registered.sort(), id)
      copies += registered.length
    }
    assert.equal(steps[0].chance.length, copies - 2, id)
    assert.ok(steps[0].state.corp.hand.includes(id))
    assert.ok(install >= 0 && install < rez && rez < revealed && revealed <= settled && settled <= next, id)
    const play = steps[install], turnUp = steps[rez]
    assert.equal(play.phase, 'action')
    assert.equal(play.side, 'corp')
    assert.equal(play.actions[play.choice].kind, 'play')
    assert.equal(play.actions[play.choice].id, id)
    assert.equal(turnUp.side, 'corp')
    assert.equal(turnUp.actions[turnUp.choice].kind, 'rez')
    assert.equal(turnUp.actions[turnUp.choice].id, id)
    const face = steps[settled].state.servers.flatMap(s => [...s.ice, ...s.root])
      .find(f => 'id' in f && f.id === id)
    assert.ok(face && 'rezzed' in face && face.rezzed, id)
  }
  assert.throws(() => probe('hedge_fund'), /rezzable Corp card/)
})

test('A Bloop rez pays for and derezzes another harmonic ice without exposing Bloop to the Runner', () => {
  const { steps, rez, settled } = exercise('bloop')
  const runs = steps.filter(s => s.actions[s.choice].kind === 'run')
  assert.deepEqual(runs.map(s => s.actions[s.choice].server), ['archives', 'hq'])
  for (const row of runs) {
    const ice = row.view.servers.find(s => s.id === 'hq')!.ice[0]
    assert.ok('id' in ice && ice.id === null)
  }
  const rezActions = steps.filter(s => s.actions[s.choice].kind === 'rez')
  assert.deepEqual(rezActions.map(s => s.actions[s.choice].id), ['reverb', 'bloop'])
  const payment = steps[rez + 1]
  assert.equal(payment.actions[payment.choice].card, 'archives.ice.0')
  const reverb = (i: number) => steps[i].state.servers.find(s => s.id === 'archives')!.ice[0] as { rezzed?: boolean }
  assert.ok(reverb(rez).rezzed && !reverb(settled).rezzed)
  assert.equal(steps[settled].state.corp.credits, 0)
})

test('The rez probe resolves additional costs and positive on-rez choices before measuring the next menu', () => {
  const p = exercise('plutus')
  const payments = p.steps.slice(p.rez + 1, p.revealed).map(s => s.actions[s.choice])
  assert.equal(payments.length, 3)
  assert.ok(payments.every(a => a.kind === 'select' && a.card?.startsWith('corp.hand.')))
  assert.deepEqual(p.steps[p.settled].state.corp.discard, payments.map(a => a.id))
  const reduced = exercise('reduced_service')
  assert.equal(reduced.steps[reduced.settled].state.corp.credits, reduced.steps[reduced.rez].state.corp.credits - 1)
  const bumi = exercise('bumi_1_0')
  const select = bumi.steps[bumi.rez + 1]
  assert.equal(select.actions[select.choice].card, 'hq.ice.0.hosted.0')
  const focus = select.view.focus
  assert.ok(focus && 'hosted' in focus && Array.isArray(focus.hosted))
  assert.deepEqual(focus.hosted.map(({ id, counters }) => ({ id, counters })), [{ id: 'botulus', counters: { virus: 1 } }])
  assert.deepEqual(bumi.steps[bumi.settled].state.runner.discard, ['botulus'])
})

test('High-cost ice is funded across turns and Wave actually searches and shuffles on a reproducible tape', () => {
  const expensive = exercise('biawak')
  const rez = expensive.steps[expensive.rez]
  assert.ok(rez.state.turn > 1 && rez.state.corp.credits >= cards.biawak.cost!)
  assert.equal(rez.state.corp.credits - expensive.steps[expensive.settled].state.corp.credits, cards.biawak.cost)
  const wave = exercise('wave', true)
  const before = wave.steps[wave.rez].state, after = wave.steps[wave.settled].state
  assert.equal(after.corp.hand.length, before.corp.hand.length + 1)
  assert.ok(after.randomIndex > before.randomIndex)
  assert.ok(wave.steps.every(s => s.tensor?.length))
  const replay = exercise('wave')
  assert.deepEqual(wave.steps.map(({ tensor, ...row }) => row), replay.steps)
})
