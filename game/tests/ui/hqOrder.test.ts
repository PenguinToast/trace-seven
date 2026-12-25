import assert from 'node:assert/strict'
import test from 'node:test'
import type { BoardEvent } from '../../types.ts'
import { hqOrder, hqOrigins } from '../../ui/table/hqOrder.ts'
import { departingHQ } from '../../ui/table/agendaFeedback.ts'

const seen = (id: string, index = 0) => ({ id, uid: 'seen-' + index })
const back = (index: number) => ({ uid: 'hidden-' + index })
const access = (id: string, index: number): BoardEvent =>
  ({ kind: 'run', at: index, side: 'runner', access: { id, from: 'hq', index } })

test('An HQ steal or paid trash takes the previously focused copy or the matching visible handle, never a title alone', () => {
  const steal = { kind: 'steal', at: 1, side: 'runner', id: 'offworld_office', uid: 'scored', from: 'hq' } as const
  const other = seen(steal.id), accessed = seen(steal.id, 1)
  const hand = [other, accessed, back(2)]
  const trash = { kind: 'trash', side: 'corp', zone: 'hand', from: 'hq', id: accessed.id } as const
  assert.equal(departingHQ(trash, hand, accessed), accessed)
  assert.equal(departingHQ(trash, hand), undefined)
  assert.equal(departingHQ({ ...trash, zone: 'root' }, hand, accessed), undefined)
  assert.equal(departingHQ({ ...trash, id: 'other' }, hand, accessed), undefined)
  assert.equal(departingHQ(steal, hand, accessed), accessed)
  assert.equal(departingHQ(steal, hand), undefined)
  assert.equal(departingHQ(steal, [other, back(1)], accessed), undefined)
  assert.equal(departingHQ({ ...steal, from: 'rd' }, hand, accessed), undefined)
  const actual = { id: steal.id, uid: steal.uid }
  assert.equal(departingHQ(steal, [other, actual]), actual)
})

test('HQ reveals use distinct anonymous slots that survive alias changes and replay seeks', () => {
  const starts = new Set<number>()
  const first = [seen('seamless_launch'), back(1), back(2)]
  const partial = [seen('hedge_fund'), seen('seamless_launch', 1), back(2)]
  const full = [seen('government_subsidy'), seen('hedge_fund', 1), seen('seamless_launch', 2)]
  const hidden = [back(0), back(1), back(2)]
  const log = [access('government_subsidy', 1), access('seamless_launch', 1), access('hedge_fund', 2), access('government_subsidy', 3)]
  for (let i = 0; i < 32; i++) {
    const match = 'match-' + i
    const a = hqOrder(first, log.slice(0, 2), 'seen-0', match, 3, 2)
    const b = hqOrder(partial, log.slice(0, 3), 'seen-0', match, 3, 3)
    const c = hqOrder(full, log, 'seen-0', match, 3, 4)
    starts.add(a.indexOf(first[0]))
    assert.equal(a.indexOf(first[0]), b.indexOf(partial[1]))
    assert.equal(b.indexOf(partial[1]), c.indexOf(full[2]))
    assert.equal(b.indexOf(partial[0]), c.indexOf(full[1]))
    assert.equal(b.filter(f => f.id).length, 2)
    const tail = log.slice(1, 3).map(e => ({ ...e, at: 0 }))
    assert.deepEqual(hqOrder(partial, tail, 'seen-0', match, 3, 3), b)
    assert.deepEqual(hqOrder(hidden, log, undefined, match, 3), hidden)
    assert.equal(hqOrder(first, log.slice(0, 2), 'seen-0', match, 2)[0], first[0])
  }
  assert.equal(starts.size, 3)
})

test('The newly accessed duplicate gets the pulse and a steal removes only its slot', () => {
  const log = [access('offworld_office', 1), access('offworld_office', 2)]
  const hand = [seen('offworld_office'), seen('offworld_office', 1), back(2)]
  const first = hqOrder([hand[0], back(1), back(2)], log.slice(0, 1), 'seen-0', 'copies', 3)
  const numbers = new Map<string, number>()
  const ordered = hqOrder(hand, log, 'seen-0', 'copies', 3, undefined, numbers)
  assert.equal(numbers.get(hand[0].uid), 2)
  assert.equal(numbers.get(hand[1].uid), 1)
  assert.equal(first.indexOf(hand[0]), ordered.indexOf(hand[1]))
  log.push({ kind: 'steal', at: 3, side: 'runner', from: 'hq', id: 'offworld_office' }, access('hedge_fund', 3))
  const next = hqOrder([seen('hedge_fund'), hand[1]], log, 'seen-0', 'copies', 3)
  const origins = hqOrigins(ordered, next, 'seen-0')
  assert.equal(ordered[origins[next.indexOf(hand[1])]], hand[1])
  assert.equal(ordered[origins[next.findIndex(f => f.uid === 'seen-0')]], hand[2])
})
