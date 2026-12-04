import assert from 'node:assert/strict'
import test from 'node:test'
import { toHeadquarters } from './finish.ts'
import type { CorpKey } from '../../heist/plans.ts'
import { availableRunners, factions, finalGoal, mastery, middleGoal, runnerIds, signaturesFor, stockLevel, teams, type RunnerKey } from '../../heist/roster.ts'
import { districtFor } from '../../heist/routes.ts'
import { bank, challenge, dealSites, emptyCollection, firstHeist, isPerfect, maxSecurity, nextHeist, offers, planHeist, signatures, souvenirs, type Collection, upgradeCollection, validCollection } from '../../heist/model.ts'

test('Changing signature cannot reroll the site systems or strand an unowned card', () => {
  for (const locked of signatures) {
    const owned = signatures.filter(id => id !== locked)
    for (let group = 0; group < 12; group++) {
      const routes = [0, 1, 2].map(n => {
        const attempt = 2 + 3 * group + n
        const signature = owned[attempt % owned.length]
        const sites = dealSites(attempt, signature)
        const other = dealSites(attempt, owned[(attempt + 1) % owned.length])
        assert.equal(sites.length, districtFor(attempt) === 'river' ? 6 : 7)
        assert.equal(new Set(sites.map(s => s.system)).size, sites.length)
        assert.equal(new Set(sites.map(s => s.job)).size, sites.length)
        assert.equal(new Set(sites.map(s => s.loot)).size, sites.length)
        assert.ok(sites.every(s => s.loot !== signature))
        assert.ok(other.every((s, i) => s.system === sites[i].system && s.job === sites[i].job && s.grid === sites[i].grid))
        return sites
      })
      assert.ok(routes.flat().some(s => s.loot === locked))
    }
  }
})

test('A Perfect III still counts, unlocks IV and survives a lower clear', () => {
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
  assert.equal(maxSecurity(c), 4)
  const replay = bank(c, { winner: 'runner', heist: { ...heist, security: 1, attempt: 5 } }, heist.loot[0])
  assert.equal(replay.clears.docklands_pass, 3)
  assert.equal(replay.records?.['criminal/jinteki'], 3)
  assert.ok(!validCollection({ ...replay, records: { 'criminal/invalid': 2 } }))
  assert.deepEqual(replay.perfect, c.perfect)
})

test('A Security IV clear upgrades both records and keeps an earlier Perfect even if a system was lost', () => {
  const first = planHeist('docklands_pass', 4, 9)
  const second = nextHeist({ ...first, bonus: true }, offers(first)[0])
  const final = nextHeist(nextHeist(second))
  const previous = {
    ...emptyCollection, clears: { docklands_pass: 3 as const }, perfect: ['docklands_pass'],
  }
  const result = { heist: final, winner: 'runner' as const }
  assert.ok(!isPerfect(result))
  const c = bank(previous, result, final.loot[0])
  assert.ok(validCollection(c))
  assert.deepEqual(c.perfect, previous.perfect)
  assert.equal(c.clears.docklands_pass, 4)
  assert.equal(c.records?.['criminal/jinteki'], 4)
  assert.equal(maxSecurity(c), 4)
  const third = nextHeist({ ...second, bonus: true }, offers(second)[0])
  assert.equal(third.stage, 3)
  assert.ok(!isPerfect({ ...result, heist: third }))
  const safe = nextHeist(third, offers(third)[0])
  assert.ok(!isPerfect({ ...result, heist: safe }))
  const all = nextHeist({ ...third, bonus: true }, offers(third)[0])
  assert.ok(isPerfect({ ...result, heist: all }))
  const earned = bank({ ...emptyCollection, attempts: 8 }, { ...result, heist: all }, all.loot[2])
  assert.deepEqual(earned.unlocked, ['docklands_pass', all.loot[2]])
  assert.deepEqual(earned.perfect, ['docklands_pass'])
  assert.ok(!validCollection({ ...c, clears: { docklands_pass: 5 } }))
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

test('Runner suggestions target uncleared matchups at the selected security', () => {
  const c = { ...emptyCollection, attempts: 5, records: {
    'criminal/jinteki': 4, 'criminal/hb': 3, 'loup/nbn': 3, 'shaper/hb': 1,
  } as const }
  assert.deepEqual(challenge(c, { runner: 'criminal', security: 3 }), { runner: 'shaper', cleared: 0 })
  assert.equal(challenge(c, { runner: 'shaper', security: 3 }), undefined)
  assert.equal(challenge(c, { runner: 'loup', security: 1 }), undefined)
})

test('Losses recruit the first crew and bank raid wins once, even on a flatline. Abandoning pays nothing', () => {
  assert.deepEqual(availableRunners(emptyCollection), ['criminal'])
  const start = planHeist('docklands_pass', 1, 1)
  const reward = offers(start)[0]
  const loss = { heist: nextHeist(start, reward), winner: 'corp' as const, reason: 'Flatline' }
  assert.equal(bank(emptyCollection, { ...loss, heistAbandoned: true }, reward), emptyCollection)
  assert.equal(bank(emptyCollection, loss), emptyCollection)
  const first = bank(emptyCollection, loss, reward)
  assert.equal(bank(first, loss, reward), first)
  assert.deepEqual(first.raids, { criminal: 1 })
  assert.deepEqual(availableRunners(first), ['criminal', 'loup'])
  let h = planHeist('docklands_pass', 1, 2)
  while (h.job !== 'hq') h = nextHeist(h, offers(h)[0])
  const next = bank(first, { heist: h, winner: 'corp' }, souvenirs(first, h)[0])
  assert.deepEqual(next.raids, { criminal: 4 })
  assert.deepEqual(availableRunners(next), ['criminal', 'sable', 'loup', 'shaper'])
  assert.ok(validCollection(next))
  for (const raids of [{ shaper: -1 }, { sable: 1 }, { criminal: 3.5 }, { criminal: 4, anarch: 3 }])
    assert.ok(!validCollection({ ...next, raids }))
})

test('Each faction earns its own recruits. Mastery counts different Corps and shares a kit only within that faction', () => {
  for (const faction of factions) {
    const [first, second, third, last] = teams[faction]
    let c: Collection = { ...emptyCollection, attempts: 5, raids: { [faction]: 4 } }
    assert.ok(availableRunners(c).includes(second))
    assert.ok(!availableRunners(c).includes(third))
    const win = (runner: RunnerKey, corp: CorpKey, signature = 'docklands_pass') => {
      const heist = toHeadquarters({ ...planHeist(signature, 1, c.attempts + 1), runner, corp })
      c = bank(c, { winner: 'runner', heist })
      assert.ok(validCollection(c))
    }
    win(second, 'hb')
    assert.ok(!availableRunners(c).includes(third))
    c = { ...c, raids: { [faction]: middleGoal } }
    assert.ok(availableRunners(c).includes(third))
    win(second, 'hb')
    assert.deepEqual(signaturesFor(c, first), ['docklands_pass'])
    win(second, 'nbn')
    const kit = mastery[second]
    for (const id of runnerIds)
      assert.equal(signaturesFor(c, id).includes(kit), teams[faction].some(r => r === id))
    win(first, 'weyland', kit)
    assert.equal(c.clears[kit], 1)
    assert.deepEqual(c.unlocked, ['docklands_pass'])
    c = { ...c, raids: { [faction]: finalGoal } }
    assert.ok(!availableRunners(c).includes(last))
    win(third, 'jinteki')
    assert.ok(!availableRunners({ ...c, raids: { [faction]: finalGoal - 1 } }).includes(last))
    assert.ok(availableRunners(c).includes(last))
    assert.ok(!validCollection({ ...c, raids: { [faction]: finalGoal + 1 } }))
  }
})

test('v2 recruits stay unlocked but later wins must follow the new ladder', () => {
  const c: Collection = { ...emptyCollection, edition: 2, attempts: 5,
    unlocked: ['docklands_pass', 'swift'], raids: { criminal: 4, shaper: 4 } }
  const before = availableRunners(c)
  assert.ok(before.includes('anarch') && before.includes('tao'))
  const h = toHeadquarters({ ...planHeist('docklands_pass', 1, 6), runner: 'sable' })
  const saved = bank(c, { heist: h, winner: 'runner' })
  assert.ok(validCollection(saved))
  const after = availableRunners(saved)
  assert.ok(before.every(id => after.includes(id)))
  assert.ok(!after.includes('mercury') && !after.includes('muslihat'))
  assert.equal(stockLevel(saved), 4)
  assert.equal(stockLevel({ ...saved, unlocked: [...saved.unlocked, 'conduit'] }), 4)
  for (const crew of [['sable', 'sable'], ['unknown'], ['topan']])
    assert.ok(!validCollection({ ...saved, legacy: { crew, stock: 3 } }))
  assert.ok(!validCollection({ ...saved, legacy: { ...saved.legacy, stock: 6 } }))
})
