import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { validGear } from '../../heist/kits.ts'
import { firstHeist, nextHeist } from '../../heist/model.ts'
import { corpPlans } from '../../heist/plans.ts'
import { heistDeal, report } from '../../heist/setup.ts'

test('Each central reveals only its own briefing. Both reports describe the same Corp across all three jobs', () => {
  const combinations = new Set<string>()
  const roots = new Set<string>()
  for (let i = 0; i < 100; i++) {
    const seed = 'briefing/' + i
    const h = firstHeist('docklands_pass', ([1, 2, 3] as const)[i % 3], 'subsidy', 'warehouse', 2)
    const warehouse = report(h, seed, ['hq'])
    const lab = nextHeist({ ...h, ...warehouse })
    const rd = report(h, seed, ['rd'])
    const plan = warehouse.dossier!.plan!, ice = rd.dossier!.ice!
    assert.deepEqual(warehouse.dossier, { plan })
    assert.deepEqual(rd.dossier, { ice })
    const finale = nextHeist({ ...lab, ...report(lab, seed, ['rd']) })
    assert.deepEqual(finale.dossier, { plan, ice })
    const { corp, setup } = heistDeal(finale, seed)
    assert.deepEqual(corp, heistDeal(h, seed).corp)
    assert.deepEqual(corp, heistDeal(lab, seed).corp)
    assert.equal(corp.identity, corpPlans[plan].identity)
    const list = Object.entries(corp.cards).flatMap(([id, n]) => Array.from({ length: n }, () => cards[id]))
    assert.equal(list.length, 44)
    assert.equal(list.reduce((total, c) => total + (c.points ?? 0), 0), 18)
    // The briefing promises a specific threat on each plan.
    const assets = list.filter(c => c.type === 'asset')
    if (plan === 'assets') assert.equal(assets.length, 18)
    if (plan === 'rush') assert.equal(assets.length, 0)
    if (plan === 'damage') assert.equal(corp.cards.fujii_asset_retrieval + corp.cards.sting, 6)
    const defenses = list.filter(c => c.type === 'ice')
    assert.equal(defenses.length, 15)
    assert.equal(defenses.filter(c => c.subtypes.includes(ice)).length, 11)
    const remote = setup.servers!.find(s => s.id === 'remote1')!
    assert.ok(cards[remote.ice![0]].subtypes.includes(ice))
    assert.ok(corp.cards[remote.root![0]])
    roots.add(remote.root![0])
    combinations.add(plan + '/' + ice)
  }
  assert.equal(combinations.size, 9)
  assert.equal(roots.size, 3)
})

test('Edition two reveals only its original central defenses and starts with no remote', () => {
  const h = { ...firstHeist('docklands_pass', 3, 'subsidy', 'lab', 2), edition: 2 } as const
  const seed = 'old game'
  const revealed = report(h, seed, ['hq', 'rd'])
  assert.equal(revealed.dossier, undefined)
  const { setup } = heistDeal(nextHeist(nextHeist(h)), seed)
  assert.deepEqual(setup.servers, [
    { id: 'hq', ice: [revealed.scouts.hq] },
    { id: 'rd', ice: [revealed.scouts.rd] },
  ])
})

test('An earlier heist retains the scouted Corp deck and original equipment through headquarters', () => {
  const old = { ...firstHeist('swift', 2, 'surveillance', 'warehouse', 4), edition: 3 } as const
  const seed = 'legacy clinic'
  const first = heistDeal(old, seed)
  const finale = { ...nextHeist(nextHeist(old)), gear: ['unity', 'azimat'] }
  const last = heistDeal(finale, seed)
  assert.deepEqual(last.corp, first.corp)
  assert.equal(last.corp.cards.nico_campaign, 3)
  assert.equal(last.corp.cards.hedge_fund, 3)
  assert.deepEqual(last.setup.rig, finale.gear)
  assert.ok(validGear(finale.gear, finale))
  assert.ok(!validGear(['unity', 'cacophony'], finale))
})
