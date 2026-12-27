import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { archivesRows } from '../../ui/cards/useArchivesOrder.ts'
import { cardChoices } from '../../ui/table/board.ts'

const samples = examples('archivesOrder')

test('acting on one Archives copy preserves the remaining order and uses only the next signed offer', () => {
  const view = samples.view('acting-one-archives-copy-preserves/view')
  const [first, second, agenda, last] = [...view.corp.discard].reverse()
  const order = { slots: [last.uid, second.uid, agenda.uid, first.uid], expanded: new Set<string>() }
  const rows = archivesRows(cardChoices(view, view.actions)!.items, order)
  assert.deepEqual(rows.map(r => r.a.card), order.slots)
  assert.equal(rows[1].item.a.card, second.uid)
  assert.ok(rows[1].open && rows[3].open)
  const next = samples.view('acting-one-archives-copy-preserves/next')
  const remaining = archivesRows(cardChoices(next, next.actions)!.items, order)
  assert.deepEqual(remaining.map(r => r.a.card), [last.uid, agenda.uid, first.uid])
  assert(remaining.every(r => next.actions.includes(r.a) && !view.actions.some(a => a.key === r.a.key)))
})
