import assert from 'node:assert/strict'
import test from 'node:test'
import { bank, emptyCollection, firstHeist, isPerfect, maxSecurity, nextHeist, offers, validCollection } from '../../heist/model.ts'

test('A Perfect heist needs both bonus breaches and a Security III win, regardless of which rewards you take', () => {
  const lab = firstHeist('jailbreak', 3, 'subsidy', 'lab', 4)
  const warehouse = nextHeist({ ...lab, bonus: true }, offers(lab)[0])
  const heist = nextHeist({ ...warehouse, bonus: true }, warehouse.bonusCard)
  const win = { heist, winner: 'runner' as const }
  assert.ok(isPerfect(win))
  assert.ok(!isPerfect({ ...win, winner: 'corp' }))
  assert.ok(!isPerfect({ ...win, heist: nextHeist(warehouse, offers(warehouse)[0]) }))
  assert.ok(!isPerfect({ ...win, heist: { ...heist, security: 2 } }))

  const c = bank(emptyCollection, win, heist.loot[1])
  assert.ok(validCollection(c))
  assert.deepEqual(c.perfect, ['jailbreak'])
  assert.deepEqual(c.unlocked, ['jailbreak', heist.loot[1]])
  assert.equal(maxSecurity(c), 3)
  const replay = bank(c, { winner: 'runner', heist: { ...heist, security: 1, attempt: 5 } }, heist.loot[0])
  assert.equal(replay.clears.jailbreak, 3)
  assert.deepEqual(replay.perfect, c.perfect)
})
