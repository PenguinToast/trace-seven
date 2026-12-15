import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import * as L from '../../engine/logMessages.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { resourceTrashLog } from '../../ui/table/resourceTrashLog.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'

function trash(resource: string) {
  const p = sample('corp', x => x)
  p.clicks = 3
  p.corp.scored = ['send_a_message']
  p.corp.hand = ['hedge_fund', 'petty_cash']
  p.runner.identity = 'sebastiao_souza_pessoa_activist_organizer'
  p.runner.tags = 1
  p.rig = [resource]
  const { corp, runner } = puzzleDecks(p)
  const g = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  const frames = [g.frame()]
  step(g, 'trash-resource')
  frames.push(g.frame())
  while (g.rig.length) {
    step(g, 'select')
    frames.push(g.frame())
  }
  return (seat: 'corp' | 'runner' | 'spectator') => {
    const views = frames.map(f => restoreView(JSON.parse(JSON.stringify(compactView(f[seat]!)))))
    const steps = views.slice(1).map((v, i) => projectStep(views[i], v, i + 1, 'history'))
    const lines = steps.flatMap(s => s.lines)
    const history = steps.map(({ batch }) => ({ ...batch, rows: logRows(batch) })).reverse()
    return { lines, receipts: logReceipts(lines, views.at(-1)!.logCount, history) }
  }
}

test('A resource trash preserves both HQ charges and only the payer sees the discarded cards', () => {
  const history = trash('manuel_lattes_de_moura')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { lines, receipts } = history(seat)
    const result = resourceTrashLog(lines, 0, receipts)!
    assert.equal(result.hq, 2)
    assert.equal(result.through, 3)
    const rows = result.receipt!.rows
    assert.deepEqual(rows[0], receipts.get(1)![0].rows.find(r => r.price))
    assert.ok(rows.every(r => !r.deltas.length))
    assert.deepEqual(rows.flatMap(r => r.faces?.map(f => f.id) ?? []),
      seat === 'corp' ? ['hedge_fund', 'petty_cash'] : [])
    if (seat !== 'corp') assert.doesNotMatch(JSON.stringify(result), /Hedge Fund|Petty Cash|hedge_fund|petty_cash/)
  }
})

test('Unfinished payments, interruptions and other movements keep their separate captions', () => {
  const { lines, receipts } = trash('manuel_lattes_de_moura')('corp')
  const through = (entries: L.StructuredLog[]) => resourceTrashLog(entries, 0, receipts)!.through
  assert.equal(through(lines.slice(0, 2)), 0)
  assert.equal(through([lines[0], L.turn(2, 'runner'), ...lines.slice(2)]), 0)
  assert.equal(through([...lines.slice(0, 3), L.event(L.text('Trashed {card}', { card: L.msg('@card', 'Telework Contract') }))]), 0)
  receipts.get(2)![0].rows[0].destination = 'removed'
  assert.equal(through(lines), 0)
})

test('Without an HQ cost only a confirmed pool debit disappears from the expanded receipt', () => {
  const { lines, receipts } = trash('telework_contract')('corp')
  const result = resourceTrashLog(lines, 0, receipts)!
  assert.equal(result.through, 1)
  assert.equal(result.hq, 0)
  assert.equal(result.receipt, undefined)
  const payment = receipts.get(1)![0]
  delete payment.rows[0].deltas[0].reason
  assert.deepEqual(resourceTrashLog(lines, 0, receipts)!.receipt, payment)
})
