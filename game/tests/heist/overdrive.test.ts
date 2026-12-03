import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { emptyCardStyles, equipStyles, grantStyles, mergeStyles, validCardStyles } from '../../cardStyles.ts'
import { nextHeist, planHeist, raid } from '../../heist/model.ts'
import { overdriveArt, overdriveId, overdriveRewards, pastOverdrive } from '../../heist/overdrive.ts'
import { systemPrintings } from '../../heist/physical.ts'
import { systemIds } from '../../heist/systems.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { systemPrintingForArt } from '../../ui/cards/systemArt.ts'
import { toHeadquarters } from './finish.ts'

test('Only hardware carried into a winning finale earns a print, including past settled wins', () => {
  const start = planHeist('docklands_pass', 1, 1, 'warehouse')
  const prize = raid(start)!
  const second = nextHeist({ ...start, bonus: true }, prize.loot)
  const finale = toHeadquarters(nextHeist(second, raid(second)!.loot))
  const win = { heist: finale, winner: 'runner' as const }
  const earned = [overdriveId(prize.system)]
  assert.deepEqual(overdriveRewards(win), earned)
  assert.deepEqual(overdriveRewards({ ...win, heist: second }), [])
  assert.deepEqual(overdriveRewards({ ...win, winner: 'corp' }), [])
  assert.deepEqual(overdriveRewards({ ...win, heistAbandoned: true }), [])
  assert.deepEqual(pastOverdrive([win], 0), [])
  assert.deepEqual(pastOverdrive([win, { ...win, heist: second }], 1), earned)
  for (const outcome of [{ audit: true as const }, { result: 'scored' as const }]) {
    const sites = finale.sites!.map(s => s.system === prize.system ? { ...s, ...outcome } : s)
    assert.deepEqual(overdriveRewards({ ...win, heist: { ...finale, sites } }), [])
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
