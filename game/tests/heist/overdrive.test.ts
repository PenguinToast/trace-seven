import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { emptyCardStyles, equipStyles, grantStyles, mergeStyles, validCardStyles } from '../../cardStyles.ts'
import { nextHeist, planHeist, raid } from '../../heist/model.ts'
import { overdriveArt, overdriveId, overdriveRewards, pastOverdrive } from '../../heist/overdrive.ts'
import { systemPrintings } from '../../heist/physical.ts'
import { nextChoices } from '../../heist/routes.ts'
import { systemIds } from '../../heist/systems.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { systemPrintingForArt } from '../../ui/cards/systemArt.ts'
import { toHeadquarters } from './finish.ts'

test('Security IV wins unlock each stolen system, including past settled wins', () => {
  const start = planHeist('docklands_pass', 4, 4)
  const prize = raid(start)!
  const second = nextHeist({ ...start, bonus: true }, prize.loot)
  const finale = toHeadquarters(nextHeist(second, raid(second)!.loot))
  const win = { heist: finale, winner: 'runner' as const }
  const earned = [overdriveId(prize.system)]
  assert.deepEqual(overdriveRewards(win), earned)
  assert.deepEqual(overdriveRewards({ ...win, heist: second }), [])
  assert.deepEqual(overdriveRewards({ ...win, winner: 'corp' }), [])
  assert.deepEqual(overdriveRewards({ ...win, heistAbandoned: true }), [])
  assert.deepEqual(pastOverdrive([win], start.attempt - 1), [])
  assert.deepEqual(pastOverdrive([win, { ...win, heist: second }], start.attempt), earned)
  for (const security of [1, 2, 3] as const) {
    const lower = { ...win, heist: { ...finale, security } }
    assert.deepEqual(overdriveRewards(lower), [])
    assert.deepEqual(pastOverdrive([lower], start.attempt), [])
  }
  const both = toHeadquarters(nextHeist({ ...second, bonus: true }, raid(second)!.loot))
  const other = overdriveId(raid(second)!.system)
  assert.deepEqual(overdriveRewards({ ...win, heist: both }), [...earned, other])
  for (const outcome of [{ audit: true as const }, { result: 'scored' as const }]) {
    const sites = both.sites!.map(s => s.system === prize.system ? { ...s, ...outcome } : s)
    assert.deepEqual(overdriveRewards({ ...win, heist: { ...both, sites } }), [other])
  }
})

test('A Security IV win without hardware earns just the skipped upgrade connected to HQ on either Floodplain route', () => {
  const start = planHeist('docklands_pass', 4, 5)
  for (const approach of nextChoices(start)) {
    const second = nextHeist(start, undefined, undefined, approach.job)
    const gate = nextChoices(second).find(s => s.job !== 'sluice')!
    const third = nextHeist(second, undefined, undefined, 'sluice')
    const win = { heist: nextHeist(third), winner: 'runner' as const }
    const earned = [overdriveId(gate.system)]
    assert.deepEqual(overdriveRewards(win), earned)
    assert.deepEqual(pastOverdrive([win], start.attempt), earned)
    const owned = grantStyles(emptyCardStyles, earned)
    assert.equal(grantStyles(owned, pastOverdrive([win], start.attempt)), owned)
  }
})

test('A cosmetic changes all four prints together in one view and still points to the same rules', () => {
  const ids = systemIds.map(overdriveId)
  const owned = grantStyles(emptyCardStyles, ids)
  assert.equal(grantStyles(owned, ids), owned)
  assert.deepEqual(owned.equipped, [])
  const classic = artworkFor(owned.equipped)
  for (const id of ids) {
    const equipped = equipStyles(owned, [id], true)
    const render = artworkFor(equipped.equipped)
    const live = artworkFor(equipped.equipped, true)
    assert.ok(validCardStyles(equipped))
    assert.equal(render(cards.hedge_fund.art), cards.hedge_fund.art)
    assert.deepEqual(equipStyles(equipped, [id], false), owned)
    for (const print of systemPrintings) {
      const { art, id: card } = print.card
      const expected = overdriveId(print.system) === id ? overdriveArt(card) : art
      assert.equal(render(cards[card].art), expected)
      assert.equal(classic(cards[card].art), art)
      assert.equal(live(art), expected === art ? art : overdriveArt(card, true))
      assert.equal(systemPrintingForArt(live(art)), print)
      assert.equal(systemPrintingForArt(expected), print)
    }
  }
})

test('Resetting one print preserves a different print earned and equipped on another device', () => {
  const [a, b] = systemIds.map(overdriveId)
  const base = equipStyles(grantStyles(emptyCardStyles, [a]), [a], true)
  const here = equipStyles(base, [a, b], false)
  const there = equipStyles(grantStyles(base, [b]), [b], true)
  assert.deepEqual(mergeStyles(base, here, there), { unlocked: [a, b], equipped: [b] })
  assert.deepEqual(equipStyles(here, [b], true), here)
})
