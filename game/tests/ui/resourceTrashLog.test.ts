import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { paidActionLog } from '../../ui/table/paidActionLog.ts'
import { checkBoardDetails } from '../audit/boardAudit.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'

function trash(resource: string, corpIdentity?: string) {
  const p = sample('corp', x => x)
  if (corpIdentity) p.corp.identity = corpIdentity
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
  const history = trash('manuel_lattes_de_moura')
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
  const history = trash('manuel_lattes_de_moura', 'au_co_the_gold_standard_in_clones')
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
  const { lines, receipts } = trash('manuel_lattes_de_moura')('corp', undefined, true)
  assert.deepEqual(paidActionLog(lines[0], 0, receipts)!.children, [])
})

test('Without an HQ cost only a confirmed pool debit disappears from the expanded receipt', () => {
  const { lines, receipts } = trash('telework_contract')('corp')
  const result = paidActionLog(lines[0], 0, receipts)!
  assert.deepEqual(result.children, [1])
  assert.equal(result.receipt, undefined)
  const payment = receipts.get(1)![0]
  delete payment.rows[0].deltas[0].reason
  assert.deepEqual(paidActionLog(lines[0], 0, receipts)!.receipt, payment)
})
