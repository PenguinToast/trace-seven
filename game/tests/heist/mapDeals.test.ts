import assert from 'node:assert/strict'
import test from 'node:test'
import { bank, dealSites, emptyCollection, nextHeist, planHeist, signatures, starterSignature, validCollection } from '../../heist/model.ts'
import { district, districtFor, districts, nextChoices, routePosition } from '../../heist/routes.ts'

test('A debrief sets the public city draw once. Abandoning, reopening or changing the loadout cannot reroll it', () => {
  const start = planHeist(starterSignature, 1, emptyCollection)
  const loss = { id: 'first', heist: start, winner: 'corp' as const, reason: 'Flatline' }
  assert.equal(bank(emptyCollection, { ...loss, heistAbandoned: true }), emptyCollection)
  const c = bank(emptyCollection, loss)
  assert.ok(validCollection(c))
  assert.ok(c.citySeed !== undefined)
  for (const citySeed of [null, 'invalid', -1, 0.25, 0x100000000])
    assert.ok(!validCollection({ ...c, citySeed }))
  const other = bank(emptyCollection, { ...loss, id: 'another career' })
  const h = planHeist(starterSignature, 1, c)
  assert.notDeepEqual(planHeist(starterSignature, 1, other).sites, h.sites)
  assert.deepEqual(planHeist(starterSignature, 1, JSON.parse(JSON.stringify(c))).sites, h.sites)
  const miss = { ...loss, id: 'second', heist: h }
  assert.equal(bank(c, { ...miss, heistAbandoned: true }), c)
  assert.equal(bank(c, miss).citySeed, c.citySeed)
  for (const signature of signatures) {
    const map = planHeist(signature, 4, c)
    assert.ok(map.sites!.every(({ job, grid, system, loot }, i) => {
      const expected = h.sites![i]
      return job === expected.job && grid === expected.grid && system === expected.system &&
        (loot === expected.loot || expected.loot === signature || loot === starterSignature)
    }))
  }
})

test('The fixed opening leads into damage and then the alternate win, without starving any unowned kit', () => {
  const intro = dealSites(1, starterSignature)
  assert.deepEqual(intro.map(s => s.loot), ['swift', 'conduit', 'pichacao', 'chisel', 'wake_implant_v2a_jrj'])
  for (let seed = 0; seed < 32; seed++) {
    assert.deepEqual(dealSites(1, starterSignature, 3, seed), intro)
    for (const signature of signatures) {
      const two = dealSites(2, signature, 3, seed)
      assert.ok(two.every(s => s.loot !== 'jeitinho' && s.loot !== signature))
      if (signature !== 'tsakhia_bankhar_gantulga' && signature !== 'jeitinho')
        assert.ok(two.some(s => s.loot === 'tsakhia_bankhar_gantulga'))
      if (signature !== 'jeitinho') assert.ok(dealSites(3, signature, 3, seed).some(s => s.loot === 'jeitinho'))
    }
    for (const locked of signatures) {
      const owned = signatures.filter(s => s !== locked)
      for (let i = 2; i <= 14; i += 3) {
        const offers = [i, i + 1, i + 2].flatMap(n => dealSites(n, owned[n % owned.length], 3, seed))
        assert.ok(offers.some(site => site.loot === locked))
      }
    }
  }
})

test('Shuffled circuits cover all districts on both kinds of night, and each Safehouse lead survives a board reload', () => {
  const tours = new Set<string>()
  for (let citySeed = 1; citySeed <= 24; citySeed++) {
    let last = districtFor(5, citySeed)
    for (let start = 6; start < 38; start += 8) {
      const maps = Array.from({ length: 8 }, (_, i) => districtFor(start + i, citySeed))
      if (start === 6) tours.add(maps.join('/'))
      for (const indices of [[0, 1, 2, 3], [4, 5, 6, 7], [0, 2, 4, 6], [1, 3, 5, 7]])
        assert.deepEqual(new Set(indices.map(i => maps[i])), new Set(Object.keys(districts)))
      for (const [i, map] of maps.entries()) {
        const attempt = start + i
        const c = { ...emptyCollection, attempts: attempt - 1, citySeed }
        assert.notEqual(map, last)
        last = map
        const sites = dealSites(attempt, starterSignature, 3, citySeed)
        assert.equal(sites.some(s => s.audit), attempt % 2 === 1)
        for (const site of sites) {
          let h = planHeist(starterSignature, 1, c, site.job)
          assert.deepEqual(h.sites, sites)
          const stage = routePosition(h, site).stage
          while (h.stage < stage) {
            const loaded = JSON.parse(JSON.stringify(h))
            assert.equal(district(loaded), map)
            assert.deepEqual(nextChoices(loaded), nextChoices(h))
            h = nextHeist(loaded, undefined, undefined, site.job)
          }
          assert.equal(h.job, site.job)
        }
      }
    }
  }
  assert.ok(tours.size > 4)
})
