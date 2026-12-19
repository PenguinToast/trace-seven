import assert from 'node:assert/strict'
import test from 'node:test'
import { historyList, historyPool, inHistoryPool } from '../formatHistory.ts'

test('release cutoffs do not admit later packs from the same rotation', () => {
  assert.equal(historyPool('standard-core_set')?.count, 113)
  assert.equal(inHistoryPool('standard-core_set', 'account_siphon'), true)
  assert.equal(inHistoryPool('standard-core_set', 'braintrust'), false)
  assert.equal(inHistoryPool('standard-what_lies_ahead', 'braintrust'), true)
  assert.equal(inHistoryPool('standard-revised_core_set', 'account_siphon'), false)
  assert.equal(inHistoryPool('standard-revised_core_set', 'sure_gamble'), true)
  assert.equal(inHistoryPool('standard-system_gateway', 'deep_dive'), false)
  assert.equal(inHistoryPool('standard-midnight_sun_booster_pack', 'deep_dive'), true)
  assert.equal(inHistoryPool('eternal-magnum_opus', 'account_siphon'), true)
  assert.equal(inHistoryPool('eternal-magnum_opus', 'deep_dive'), false)
  for (const excluded of ['the_syndicate_profit_over_principle', 'cyber_bureau_keeping_the_peace'])
    assert.equal(inHistoryPool('eternal-vantage_point', excluded), false)
})

test('updates within a release retain earlier pairings and never default to experimental Sunset', () => {
  assert.deepEqual(historyPool('standard-kala_ghoda')?.lists, ['napd_mwl_1_0', ''])
  const automata = historyPool('standard-the_automata_initiative')!
  assert.ok(automata.lists.includes('sunset_ban_list_24_01'))
  assert.equal(automata.list, 'standard_ban_list_23_09')
  assert.ok(!historyPool('standard-rebellion_without_rehearsal')!.lists.includes('sunset_ban_list_24_01'))
  assert.deepEqual(historyPool('startup-rebellion_without_rehearsal')?.lists, ['startup_ban_list_24_09', ''])
  assert.equal(historyList('startup_ban_list_24_09')?.date, '2024-09-20')
  assert.equal(historyList('startup_balance_update_26_03')?.maxBigAgendas, 3)
  const april = historyList('startup_balance_update_26_05')!
  assert.equal(april.version, '26.04')
  assert.equal(april.maxBigAgendas, 4)
})

test('the printed Eternal lists restore missing bans, the changing copy limit and Ritual', () => {
  assert.ok(historyList('eternal_mwl_1_0')!.banned.includes('museum_of_history'))
  assert.ok(!historyList('eternal_mwl_1_1')!.banned.includes('museum_of_history'))
  assert.equal(historyList('eternal_points_list_23_11')?.copyLimits.astroscript_pilot_program, 1)
  const current = historyList('eternal_points_list_26_03')!
  assert.equal(current.copyLimits.astroscript_pilot_program, 3)
  assert.equal(current.points.ritual, 1)
  assert.equal(current.pointLimit, 7)
})
