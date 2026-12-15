import assert from 'node:assert/strict'
import test from 'node:test'
import type { BoardEvent } from '../../types.ts'
import { hqOrder, hqOrigins } from '../../ui/table/hqOrder.ts'

const seen = (id: string, index = 0) => ({ id, uid: 'seen-' + index })
const back = (index: number) => ({ uid: 'hidden-' + index })
const access = (id: string, index: number): BoardEvent =>
  ({ kind: 'run', at: index, side: 'runner', access: { id, from: 'hq', index } })

test('HQ follows this breach in access order, using only faces still visible to the Runner', () => {
  const log = [access('government_subsidy', 1), access('seamless_launch', 1), access('hedge_fund', 2)]
  const partial = [seen('hedge_fund'), seen('seamless_launch', 1), back(2)]
  assert.deepEqual(hqOrder(partial, log, 'seen-0'), [partial[1], partial[0], partial[2]])

  log.push(access('government_subsidy', 3))
  const full = [seen('government_subsidy'), seen('hedge_fund', 1), seen('seamless_launch', 2)]
  assert.deepEqual(hqOrder(full, log, 'seen-0'), [full[2], full[1], full[0]])
  const hidden = [back(0), back(1), back(2)]
  assert.deepEqual(hqOrder(hidden, log), hidden)
})

test('The newly accessed duplicate gets the focus handle and a stolen copy leaves HQ', () => {
  const log = [access('offworld_office', 1), access('offworld_office', 2)]
  const hand = [seen('offworld_office'), seen('offworld_office', 1), back(2)]
  const ordered = hqOrder(hand, log, 'seen-0')
  assert.deepEqual(ordered, [hand[1], hand[0], hand[2]])
  assert.deepEqual(hqOrigins(ordered, [back(0), back(1)], 'seen-0'), [0, 2])
  assert.deepEqual(hqOrigins([hand[0], back(1)], [seen('hedge_fund')], 'seen-0'), [1])
})
