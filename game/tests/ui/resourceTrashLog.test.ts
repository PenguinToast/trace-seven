import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { paidActionLog } from '../../ui/table/paidActionLog.ts'
import { checkBoardDetails } from '../audit/boardAudit.ts'

const samples = examples('resourceTrashLog')

// Each case starts before the debit. Manuel's additional cost then
// requires two separate HQ selections before the resource is trashed.
const charges = { manuel: 0, auCo: 1, telework: 3 }
function trash(scenario: keyof typeof charges) {
  const index = charges[scenario]
  const frames = [samples.frame('trash/frames', index), samples.frame('trash/frame', index)]
  if (scenario !== 'telework') {
    const first = index * 2
    frames.push(samples.frame('trash/frame2', first), samples.frame('trash/frame2', first + 1))
  }
  return (seat: 'corp' | 'runner' | 'spectator', end = frames.length, unlinked = false) => {
    const views = frames.slice(0, end).map(f => restoreView(JSON.parse(JSON.stringify(compactView(f[seat]!)))))
    if (unlinked) for (const view of views) view.events = view.events?.map(e => {
      if (e.kind !== 'trash') return e
      const { owner, role, ...old } = e
      return old
    })
    const steps = views.slice(1).map((v, i) => projectStep(views[i], v, i + 1, 'history'))
    steps.forEach(({ batch }, i) => checkBoardDetails(views[i], views[i + 1], batch.rows))
    const lines = steps.flatMap(s => s.lines)
    const history = steps.map(({ batch }) => ({ ...batch, rows: logRows(batch) })).reverse()
    return { lines, receipts: logReceipts(lines, views.at(-1)!.logCount, history) }
  }
}

test('A resource trash preserves both HQ charges and only the payer sees the discarded cards', () => {
  const history = trash('manuel')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { lines, receipts } = history(seat)
    const result = paidActionLog(lines[0], 0, receipts)!
    assert.deepEqual(result.children, [1, 2, 3])
    const rows = result.receipt!.rows
    assert.deepEqual(rows[0], receipts.get(1)![0].rows.find(r => r.price))
    assert.ok(rows.every(r => !r.deltas.length))
    assert.deepEqual(rows.flatMap(r => r.faces?.map(f => f.id) ?? []),
      seat === 'corp' ? ['hedge_fund', 'petty_cash'] : [])
    if (seat !== 'corp') assert.doesNotMatch(JSON.stringify(result), /Hedge Fund|Petty Cash|hedge_fund|petty_cash/)
  }
})

test('Only owned costs and results fold, even when Au Co triggers between trashes', () => {
  const history = trash('auCo')
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { lines, receipts } = history(seat)
    const result = paidActionLog(lines[0], 0, receipts)!
    assert.equal(result.action.key, 'Corp trashes {card}')
    assert.deepEqual(result.children, [1, 3, 5])
    assert.match(lines[2].raw, /power counter/)
    assert.match(lines[4].raw, /power counter/)
    const partial = history(seat, 3)
    const pending = paidActionLog(partial.lines[0], 0, partial.receipts)!
    assert.equal(pending.action.key, 'Corp pays to trash {card}')
    assert.deepEqual(pending.children, [])
  }
})

test('Matching captions without recorded ownership remain separate', () => {
  const { lines, receipts } = trash('manuel')('corp', undefined, true)
  assert.deepEqual(paidActionLog(lines[0], 0, receipts)!.children, [])
})

test('Without an HQ cost only a confirmed pool debit disappears from the expanded receipt', () => {
  const { lines, receipts } = trash('telework')('corp')
  const result = paidActionLog(lines[0], 0, receipts)!
  assert.deepEqual(result.children, [1])
  assert.equal(result.receipt, undefined)
  const payment = receipts.get(1)![0]
  delete payment.rows[0].deltas[0].reason
  assert.deepEqual(paidActionLog(lines[0], 0, receipts)!.receipt, payment)
})
