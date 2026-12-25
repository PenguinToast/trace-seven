import test from 'node:test'
import assert from 'node:assert/strict'
import { knownFormat } from '../../catalog.ts'
import { chosenFormat, defaultChoice, latest, roomChoice } from '../../ruleChoice.ts'

test('A regular room choice follows list updates while exact and legacy choices preserve the reviewed edition', () => {
  const format = 'history:standard-elevation:standard_ban_list_25_10'
  const follow = roomChoice({ format, ruleChoice: { current: 'standard' } })
  const pinned = roomChoice({ format, ruleChoice: { exact: format } })
  assert.equal(chosenFormat(follow), latest('standard'))
  assert.equal(chosenFormat(pinned), format)
  assert.deepEqual(roomChoice({ format }), pinned)
  const today = chosenFormat(follow)
  assert.deepEqual(roomChoice({ format: today, ruleChoice: { exact: today } }), { exact: today })
  for (const format of ['open', 'unlimited', 'starter']) assert.deepEqual(roomChoice({ format }), { exact: format })
  for (const format of ['core', 'system_gateway', 'missing']) assert.deepEqual(roomChoice({ format }), defaultChoice)
})

test('The catalog rejects invalid combinations of card pools and ban lists', () => {
  const format = 'history:standard-elevation:standard_ban_list_25_10'
  assert.ok(knownFormat(format))
  for (const id of ['constructor', 'history:standard-vantage_point:', format + ':',
    'history:standard-elevation:napd_mwl_1_0', 'history:standard-elevation:startup_balance_update_25_04'])
    assert(!knownFormat(id))
})
