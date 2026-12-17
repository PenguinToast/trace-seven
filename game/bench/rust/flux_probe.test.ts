import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './flux_probe.ts'

const steps = (method: Parameters<typeof probe>[0], charge: boolean) =>
  probe(method, charge).filter(r => r.type === 'step')
type Step = ReturnType<typeof steps>[number]

function power(row: Step) {
  const piece = row.view.rig[0]
  assert.ok('counters' in piece)
  const c = piece.counters
  assert.ok(c && typeof c === 'object' && 'power' in c)
  return c.power
}

function checkHost(row: Step, broken: number) {
  const ice = row.view.servers.find(s => s.id === 'hq')!.ice[0]
  assert.ok('hosted' in ice && 'subs' in ice && row.tensor?.length)
  assert.ok(Array.isArray(ice.hosted) && ice.hosted.length === 1 && ice.hosted[0].id === 'flux_capacitor')
  assert.deepEqual(ice.subs, [0, 1, 2].map(i => [Number(i < broken), 0]))
}

test('A full break can create a valid Flux target after both abilities match', () => {
  const early = steps('curupira', false), late = steps('curupira', true)
  const order = early.find(r => r.actions[0].pickPurpose === 'order')!
  assert.deepEqual(early.slice(0, order.step), late.slice(0, order.step))
  assert.deepEqual(order.tensor, late[order.step].tensor)
  assert.deepEqual(order.actions.map(a => [a.id, a.trigger, a.card]), [
    ['flux_capacitor', 'break', 'hq.ice.0.hosted.0'],
    ['curupira', 'fullBreak', 'rig.0'],
  ])
  assert.equal(early.length, order.step + 2)
  assert.equal(power(early.at(-1)!), 1)
  const offer = late[order.step + 1]
  assert.equal(power(offer), 1)
  assert.deepEqual(offer.actions.map(a => a.id ?? a.mode), ['curupira', 'decline'])
  assert.equal(power(late.at(-1)!), 2)
})

for (const method of ['clicks', 'cleaver', 'endurance'] as const) {
  test(`Hosted Flux offers one charge after the first activation with ${method}`, () => {
    const decline = steps(method, false), accept = steps(method, true)
    const first = accept.findIndex(r => r.choice !== decline[r.step].choice)
    assert.ok(first > 0)
    assert.deepEqual(accept.slice(0, first), decline.slice(0, first))
    assert.deepEqual(accept[first].tensor, decline[first].tensor)
    for (const rows of [decline, accept]) {
      const start = rows.find(r => r.phase === 'encounter-ice')!
      const offer = rows[first], after = rows.at(-1)!
      const charged = Number(rows === accept)
      const host = rows.find(r => r.actions[r.choice].pickPurpose === 'hostOnIce')!
      assert.equal(host.actions[host.choice].card, 'hq.ice.0')
      assert.equal(rows.filter(r => r.view.focus && 'id' in r.view.focus &&
        r.view.focus.id === 'flux_capacitor' && r.actions.some(a => a.mode === 'decline')).length, 1)
      assert.deepEqual(offer.actions.map(a => a.id ?? a.mode),
        [method === 'endurance' ? 'endurance' : 'dr_nuka_vrolyck', 'decline'])
      assert.equal(offer.actions[offer.choice].kind, charged ? 'select' : 'choice')
      checkHost(start, 0)
      checkHost(offer, method === 'clicks' ? 1 : 2)
      checkHost(after, 3)
      assert.equal(power(offer), 2)
      if (method === 'clicks') {
        assert.equal(rows.filter(r => r.actions[r.choice].kind === 'runner-ability').length, 3)
        assert.deepEqual([start, offer, after].map(r => r.view.runner.clicks), [3, 2, 0])
      } else {
        assert.equal(start.actions[start.choice].dynamic, 'auto-pump-and-break')
        // The second activation is paid and completed before priority returns.
        assert.equal(after.step, offer.step + 1)
        if (method === 'cleaver')
          assert.deepEqual([start, offer, after].map(r => r.view.runner.credits), [8, 1, 0])
        else assert.equal(power(start), 4)
      }
      assert.equal(power(after), method === 'endurance' ? charged : 2 + charged)
    }
  })
}
