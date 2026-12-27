import assert from 'node:assert/strict'
import { amount } from '../../engine/logMessages.ts'
import { msg } from '../../engine/messages.ts'
import { logWindow } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { hasDetails, type ChangeRow, type ChangeStep } from '../../ui/table/changeSummary.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { checkBoardDetails, checkStats } from './boardAudit.ts'
import { checkPayments } from './paymentAudit.ts'
import { checkOwners, ledger } from './receiptChecks.ts'

// Native samples are independent snapshots. Adjacent lines in a file
// can belong to different tests, seats and forks. Only the paired UI
// tests provide an explicit predecessor for balance and motion checks.
export function checkLedger(group: string, role: string, view: View, previous?: View) {
  const viewer = role === 'public' ? 'spectator' : role
  assert.ok(viewer === 'corp' || viewer === 'runner' || viewer === 'omni' || viewer === 'spectator', group)
  // Some synthetic fixtures exercise signed controls without a journal.
  // In those fixtures there must be no orphaned accounting data either.
  if (view.logCount === undefined && ['decision', 'movement', 'resumed'].includes(group)) {
    assert.ok(!view.log.length && !view.receipts && view.eventCount === undefined &&
      !view.events?.length && !view.resources?.length && !view.boardReceipts?.length &&
      !view.statChanges?.length && !view.cascades?.length, 'Detail without a transcript in ' + group)
    return
  }
  const { batch } = projectStep(previous, view, previous ? 1 : 0, 'live')
  checkOwners(viewer, view, batch.rows, previous)
  if (previous) {
    checkBoardDetails(previous, view, batch.rows)
    checkStats(previous, view)
  }
  checkPayments(view)
  checkDisplay(view, batch, logWindow(view))
}

function inspections(rows: ChangeRow[]) {
  return rows.flatMap(r => [
    ...(r.faces?.map(f => 'face ' + f.uid) ?? []),
    ...(r.revealed?.map(id => 'reveal ' + id) ?? []),
    ...(r.award ? ['award ' + r.award.id] : []),
    ...(r.destination ? [r.side + ' ' + r.destination + ' ' + r.label] : []),
  ]).sort()
}

function checkDisplay(view: View, batch: ChangeStep, lines: ReturnType<typeof logWindow>) {
  // Compare to the board even when the UI would skip this step entirely.
  const prices = view.boardReceipts?.filter(r => r.kind === 'price') ?? []
  assert.deepEqual(batch.prices ?? [], prices, 'Lost or changed price in log history')
  if (!hasDetails(batch)) {
    assert.equal(prices.length, 0, 'Price omitted from log history')
    return
  }
  const prior = view.logCount! - lines.length
  const display = { ...batch, rows: logRows(batch) }
  const receipts = logReceipts(lines, view.logCount, [display])
  const rendered = [...receipts.values()].flat()
  const shown = rendered.flatMap(receipt => receipt.rows)
  const expected = batch.rows.flatMap(row => row.captioned ? [] : row.deltas)
  assert.deepEqual(shown.filter(r => r.price).map(r => [r.logAt, r.side]).sort(),
    prices.filter(r => r.at > prior).map(r => [r.at, lines[r.at - prior - 1].side]).sort(), 'Lost, duplicated or misplaced price')
  for (const price of prices)
    assert.equal(price.parts.reduce((n, p) => n + p.amount, price.base), price.paid, 'Price breakdown must balance')
  const actual = shown.flatMap(row => row.deltas)
  const grouped = new Map<number, number>()
  for (const row of display.rows) for (const activation of row.activations ?? [])
    grouped.set(activation.at, row.logAt!)
  for (const group of batch.breaks ?? []) {
    // Hidden activations cannot have any visible rows of their own.
    for (let at = group.first; at < group.last; at++) assert.ok(!receipts.has(at - prior))
    const paid = group.replaced.flatMap(row => row.deltas.filter(d => d.reason === 'paid'))
    for (const d of paid) if (typeof d.owner === 'number') grouped.set(d.owner, group.last)
    const total = paid.reduce((n, d) => n - d.amount, 0)
    assert.deepEqual(group.caption.message.args?.[1], amount('credits', msg('{0}₡', total)),
      'Wrong break total ' + group.caption.raw)
    assert.ok(group.details.every(row => row.logAt === group.last && shown.includes(row)))
    // A purely pool-funded break quotes the entire price in the headline.
    if (paid.every(d => d.kind === 'credits') && !group.details.some(r => r.deltas.length)) actual.push(...paid)
  }
  assert.deepEqual(ledger(actual, grouped), ledger(expected, grouped), 'Lost or duplicated detail after grouping')
  assert.deepEqual(inspections(shown), inspections(batch.rows), 'Lost or duplicated card detail')
  assert.deepEqual(rendered.flatMap(r => r.cascades?.map(c => c.seq) ?? []).sort(),
    batch.cascades?.filter(c => typeof c.owner === 'number' && c.owner > prior).map(c => c.seq).sort() ?? [],
    'Lost or duplicated ice resolution')
  for (const [at, groups] of receipts) for (const group of groups) {
    for (const row of group.rows) assert.equal(row.logAt ?? row.drawAt, group.standalone ? undefined : at + prior)
    for (const cascade of group.cascades ?? []) assert.equal(cascade.owner, at + prior)
  }
  // A clipped parent must hide its details, never move them onto a neighbor.
  const offset = Math.max(0, lines.length - 12)
  if (offset) {
    const compact = logReceipts(lines.slice(offset), view.logCount, [display])
    for (const [at, group] of receipts) if (at > offset) assert.deepEqual(compact.get(at - offset), group)
    for (const at of compact.keys()) assert.ok(receipts.has(at + offset))
  }
}
