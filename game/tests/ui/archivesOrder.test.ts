import assert from 'node:assert/strict'
import test from 'node:test'
import { boardMoves } from '../../boardMoves.ts'
import { archivesRows } from '../../ui/cards/useArchivesOrder.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { breach } from '../engine/archivesFixture.ts'

test('acting on one Archives copy preserves the remaining order and uses only the next signed offer', () => {
  const { g, tools, cards: [first, second, agenda, last], pick } = breach(
    ['archives_interface', 'cupellation'], ['hedge_fund', 'hedge_fund', 'offworld_office', 'ice_wall'])
  const view = g.project('runner')
  const order = { slots: [last.uid, second.uid, agenda.uid, first.uid], expanded: new Set<string>() }
  const rows = archivesRows(cardChoices(view, view.actions)!.items, order)
  assert.deepEqual(rows.map(r => r.a.card), order.slots)
  assert.equal(rows[1].item.a.card, second.uid)
  assert.ok(rows[1].open && rows[3].open)

  const chosen = pick(second, tools[1])
  const archives = { quote: view.archivesQuote!, picks: [chosen] }
  for (const move of boardMoves(g, chosen.key, { archives })) g.apply('runner', move.key, move.plan)
  assert.equal(second.host, tools[1])
  const next = g.project('runner')
  const remaining = archivesRows(cardChoices(next, next.actions)!.items, order)
  assert.deepEqual(remaining.map(r => r.a.card), [last.uid, agenda.uid, first.uid])
  assert(remaining.every(r => next.actions.includes(r.a) && !view.actions.some(a => a.key === r.a.key)))
})
