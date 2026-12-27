import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { scoreOrder } from '../../ui/table/scoreOrder.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { cardStats } from '../../ui/cards/cardStats.ts'

const samples = examples('scoreOrder')

test('score areas preserve history but display live effects first, newest first within each group', () => {
  const hub = { uid: 'iYqiyUwnMWTIqI', id: 'superconducting_hub' }, edition = { uid: 'g5ibMmY0Gkawvg', id: 'remastered_edition' }
  const first = { uid: 'RbKZJrJRmEN_Nz', id: 'sting' }, last = { uid: 'hahhS6LcUiz6o_', id: 'sting' }
  const v = samples.view('score-areas-preserve-history-but/runner')
  const [a, b, c, d] = v.corp.scored
  const { piles, visible } = scoreOrder(v, 3, new Set())
  assert.deepEqual(piles.corp, [c, b, d, a])
  assert.deepEqual(visible, new Set([c, b, d]))
  assert.deepEqual(v.corp.scored, [a, b, c, d])
  const spent = scoreOrder(samples.view('score-areas-preserve-history-but/spent'), 2, new Set())
  assert.deepEqual(spent.piles.corp.map(f => f.uid), [hub.uid, last.uid, edition.uid, first.uid])
})

test('shared tray space keeps a playable or chosen agenda in reach without changing either pile order', () => {
  const v = samples.view('shared-tray-space-keeps-playable/corp')
  const [lead, hub] = v.corp.scored
  const [oracle, stolen] = v.runner.scored
  const resting = scoreOrder(v, 2, new Set())
  assert.deepEqual(resting.visible, new Set([hub, oracle]))
  assert.deepEqual(resting.piles.runner, [oracle, stolen])
  const ready = new Set([lead.uid])
  const playing = scoreOrder(v, 1, ready)
  assert.deepEqual(playing.piles, resting.piles)
  assert.deepEqual(playing.visible, new Set([lead]))
  assert.deepEqual(scoreOrder(v, 1, ready, oracle).visible, new Set([oracle]))
})

test('a Runner condition on one of two identical scored agendas stays on that Corp copy', () => {
  const a = { uid: 'iYqiyUwnMWTIqI', id: 'hostile_takeover' }
  const before = samples.frame('runner-condition-one-two-identical/before')
  const hosted = samples.frame('runner-condition-one-two-identical/hosted')
  for (const seat of ['runner', 'corp'] as const) {
    const view = hosted[seat]
    const [target, other] = view.corp.scored
    assert.deepEqual(scoreOrder(view, 1, new Set()).visible, new Set([target]))
    assert.equal(cardStats(target, { scored: true })[0].count, 0)
    assert.equal(cardStats(other, { scored: true })[0].count, 1)
    const changes = boardChanges(before[seat], view)
    assert.ok(changes.some(c => c.uid === a.uid && c.hosted === target.hosted![0].uid))
    assert.ok(!changes.some(c => c.side === 'runner' && c.target === 'score'))
  }
})
