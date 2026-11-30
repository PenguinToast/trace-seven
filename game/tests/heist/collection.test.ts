import assert from 'node:assert/strict'
import test from 'node:test'
import { bank, emptyCollection, firstHeist, isPerfect, maxSecurity, nextHeist, offers, upgradeCollection, validCollection } from '../../heist/model.ts'

test('A Perfect heist needs both bonus breaches and a Security III win, regardless of which rewards you take', () => {
  const lab = firstHeist('docklands_pass', 3, 'subsidy', 'lab', 4)
  const warehouse = nextHeist({ ...lab, bonus: true }, offers(lab)[0])
  const heist = nextHeist({ ...warehouse, bonus: true }, warehouse.bonusCard)
  const win = { heist, winner: 'runner' as const }
  assert.ok(isPerfect(win))
  assert.ok(!isPerfect({ ...win, winner: 'corp' }))
  assert.ok(!isPerfect({ ...win, heist: nextHeist(warehouse, offers(warehouse)[0]) }))
  assert.ok(!isPerfect({ ...win, heist: { ...heist, security: 2 } }))

  const c = bank(emptyCollection, win, heist.loot[1])
  assert.ok(validCollection(c))
  assert.deepEqual(c.perfect, ['docklands_pass'])
  assert.deepEqual(c.unlocked, ['docklands_pass', heist.loot[1]])
  assert.equal(maxSecurity(c), 3)
  const replay = bank(c, { winner: 'runner', heist: { ...heist, security: 1, attempt: 5 } }, heist.loot[0])
  assert.equal(replay.clears.docklands_pass, 3)
  assert.equal(replay.records?.['criminal/jinteki'], 3)
  assert.ok(!validCollection({ ...replay, records: { 'criminal/invalid': 2 } }))
  assert.deepEqual(replay.perfect, c.perfect)
})

test('Old records carry over once and an unfinished old heist can still bank its loot', () => {
  const old = { attempts: 8, unlocked: ['jailbreak', 'docklands_pass'], clears: { docklands_pass: 3 }, perfect: ['docklands_pass'] }
  assert.ok(validCollection(old))
  const c = upgradeCollection(old)
  assert.ok(validCollection(c))
  assert.deepEqual(c.unlocked, ['docklands_pass', 'wake_implant_v2a_jrj'])
  assert.deepEqual(c.perfect, ['wake_implant_v2a_jrj'])
  assert.equal(upgradeCollection(c), c)
  assert.equal(c.records?.['criminal/jinteki'], 3)
  const legacy = { ...firstHeist('jailbreak', 2, 'subsidy', 'warehouse', 9), edition: undefined }
  const heist = nextHeist(nextHeist(legacy, 'bravado'))
  const earned = bank(c, { heist, winner: 'runner' }, 'pichacao')
  assert.ok(validCollection(earned))
  assert.ok(earned.unlocked.includes('pichacao'))
  assert.equal(earned.clears.docklands_pass, 2)
  assert.equal(earned.clears.wake_implant_v2a_jrj, 3)
})
