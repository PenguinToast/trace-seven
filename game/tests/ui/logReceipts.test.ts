import assert from 'node:assert/strict'
import test from 'node:test'
import { logWindow, newEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { paymentReceipt, summarizeChanges, type ChangeStep } from '../../ui/table/changeSummary.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { exercise, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function receipts(view: View, previous?: View, mode: ChangeStep['mode'] = 'live', lines = logWindow(view)) {
  const batch: ChangeStep = {
    step: 1, turn: view.turn, mode, logCount: view.logCount, newLines: previous ? newEvents(previous, view).length : 0,
    rows: summarizeChanges(previous, view).rows,
  }
  return logReceipts(lines, view.logCount, [batch])
}

test('Nico Campaign payouts stay on their own copies across trash, private draws and the mandatory draw', () => {
  const g = fixture(true)
  const campaigns = [live(g, 'nico_campaign'), live(g, 'nico_campaign')]
  campaigns[0].counters.credit = 3
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const lines = logWindow(view)
    const payouts = lines.flatMap((m, i) => m.raw === 'corp gains 3 credits · Nico Campaign' ? [i + 1] : [])
    assert.equal(payouts.length, 2)
    assert.equal(lines.at(-1)?.raw, 'corp draws 1 card')
    for (const mode of ['live', 'replay', 'history'] as const) {
      const previous = mode === 'history' ? undefined : before[seat]
      const all = receipts(view, previous, mode)
      for (const [i, at] of payouts.entries()) {
        const [receipt] = all.get(at)!
        assert.equal(receipt.standalone, false)
        assert.deepEqual(receipt.rows.map(row => row.deltas.map(d => [d.sourceUid, d.amount])),
          [[[campaigns[i].uid, -3], [campaigns[i].uid, 3]]])
      }
      const tail = receipts(view, previous, mode, lines.slice(-1))
      if (seat === 'corp' && previous) {
        assert.deepEqual(tail.get(1)?.[0].rows.map(row => row.faces?.[0].uid), [view.corp.hand.at(-1)?.uid])
      } else assert.equal(tail.size, 0)
    }
  }
})

test('A split payment stays on the payment line when a different effect follows', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'funhouse', 'rd')
  install(g, 'cezve')
  g.corp.badPub = 1
  start(g)
  const choose = (label: string) => g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  choose('Take 1 tag')
  step(g, 'continue')
  const before = g.frame()
  choose('Pay 4 credits')
  exercise(g.draw('runner', 1))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const paid = view.log.findIndex(line => line.includes('pays 4 credits to avoid')) + 1
    const all = receipts(view, before[seat])
    const row = all.get(paid)![0].rows[0]
    assert.deepEqual(paymentReceipt(row)?.shares.map(s => [s.name, s.amount]), [['Run', 1], ['Cezve', 2], ['Pool', 1]])
    assert.ok(paid < view.log.length)
    assert.equal(all.get(view.log.length)?.[0].rows.length, seat === 'runner' ? 1 : undefined)
  }
})

test('Pool losses and emptied banks follow the matching source and the exact trashed copy', () => {
  const g = fixture(true)
  const campaign = live(g, 'nico_campaign')
  start(g)
  const before = g.frame()
  g.resources.reset()
  g.gain('runner', -1, campaign)
  exercise(g.trash(campaign))
  exercise(g.draw('corp', 1))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const all = receipts(view, before[seat])
    const loss = view.log.findIndex(line => line === 'runner loses 1 credit · Nico Campaign') + 1
    const trash = view.log.findIndex(line => line === 'Trashed Nico Campaign') + 1
    assert.deepEqual(all.get(loss)?.[0].rows.map(r => [r.side, r.deltas[0].amount]), [['runner', -1]])
    assert.deepEqual(all.get(trash)?.[0].rows.map(r => [r.side, r.deltas[0].amount]), [['corp', -6]])
    assert.equal(all.get(view.log.length)?.length, seat === 'corp' ? 1 : undefined)
  }
})
