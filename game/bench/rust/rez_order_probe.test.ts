import assert from 'node:assert/strict'
import test from 'node:test'
import { labBarrier } from './rez_order_probe.ts'

test('Ablative Barrier resolves the replacement and any Grid payout before returning initiation priority', () => {
  const sample = (before: number, branch: Parameters<typeof labBarrier>[1]) => {
    const { rows, order } = labBarrier(before, branch)
    const states = rows.filter(r => r.type === 'step').slice(order)
    const initial = states[0].state.corp
    const last = states.at(-1)!
    const root: { id?: string }[] = last.state.servers.find(s => s.id === 'remote2')!.root
    assert.equal(last.side, 'runner')
    assert.equal(last.window, 'initiation')
    return {
      cards: root.map(p => p.id),
      hand: last.state.corp.hand.length - initial.hand.length,
      credits: last.state.corp.credits - initial.credits,
    }
  }
  const grid = 'tranquility_home_grid', asset = 'regolith_mining_license'
  assert.deepEqual(sample(0, 'decline'), { cards: [grid], hand: 0, credits: 0 })
  assert.deepEqual(sample(1, 'replace'), { cards: [asset], hand: -1, credits: 0 })
  assert.deepEqual(sample(2, 'gain'), { cards: [grid, asset], hand: -1, credits: 2 })
  assert.deepEqual(sample(0, 'draw'), { cards: [grid, asset], hand: 0, credits: 0 })
})
