import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { offerTrial } from '../../heist/drafts.ts'
import { kitFor, poolFor, validSideboard, sideboardFor } from '../../heist/kits.ts'
import { bank, emptyCollection, nextHeist, offers, planHeist, raid, signatures, souvenirs, validCollection } from '../../heist/model.ts'
import { mastery, runnerIds } from '../../heist/roster.ts'
import { heistDeck, openingGrip } from '../../heist/rules.ts'

test('Trials open after two debriefs, expand in stages and do not repeat a passed offer', () => {
  const intro = planHeist('docklands_pass', 1, 2)
  for (const h of [intro, { ...intro, attempt: 5, edition: 22 as const }]) {
    assert.equal(offerTrial(h, 'no trial'), h)
  }
  for (const [attempt, count] of [[3, 6], [6, 9], [10, 12]]) {
    const h = planHeist('docklands_pass', 1, attempt)
    const ids = new Set<string>()
    for (let i = 0; i < 160; i++) {
      const won = offerTrial(h, 'won/' + i)
      assert.equal(offerTrial(won, 'second draw'), won)
      const [mapped, trial] = offers(won)
      assert.equal(mapped, raid(h)!.loot)
      assert(Object.values(mastery).includes(trial))
      ids.add(trial)
      const second = offerTrial(nextHeist(won, mapped), 'won/' + i)
      assert(!offers(second).includes(trial))
    }
    assert.equal(ids.size, count)
  }
})

test('Three trials replace cards, support lead changes and earn raid credit without unlocking a starter', () => {
  for (const runner of runnerIds) for (const signature of [...signatures, mastery[runner]]) {
    const c = { ...emptyCollection, attempts: 9, unlocked: [...signatures] }
    let h = { ...planHeist(signature, 2, c), runner }
    const chosen: string[] = []
    for (let i = 0; i < 3; i++) {
      const won = offerTrial(h, runner + '/' + signature + '/' + i)
      const [, trial] = offers(won)
      assert(trial && trial !== signature && !chosen.includes(trial))
      if ([signature, ...chosen].some(id => cards[id].subtypes.includes('console')))
        assert(!cards[trial].subtypes.includes('console'))
      chosen.push(trial)
      h = { ...nextHeist(won, trial), runner, lead: trial }
      assert.deepEqual(h.loot, chosen)
      assert.equal(openingGrip(h)[0], trial)
      assert(kitFor(h, trial).support.every(id => poolFor(h).includes(id)))
      assert(validSideboard(sideboardFor(h), h))
      const deck = heistDeck(h).cards
      assert.equal(deck[signature], signature === 'jeitinho' ? 3 : 2)
      assert.equal(deck[trial], 1)
      assert.equal(deck.side_hustle, 1)
      assert.equal(deck.verbal_plasticity, i >= 1 ? 1 : 2)
      assert.equal(deck.sure_gamble, 3)
      assert.equal(Object.values(deck).reduce((sum, n) => sum + n, 0), 30)
      assert(Object.values(deck).every(n => n <= 3))
    }
    assert.equal(offerTrial(h, 'finale'), h)
    assert.deepEqual(souvenirs(c, h), [])
    const result = { heist: h, winner: 'runner' as const }
    assert.equal(bank(c, result, chosen[0]), c)
    const after = bank(c, result)
    assert(validCollection(after))
    assert.equal(after.clears[signature], 2)
    assert.deepEqual(after.unlocked, signatures)
    assert.deepEqual(Object.values(after.raids!), [3])
  }
})
