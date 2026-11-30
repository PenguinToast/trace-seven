import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { validGear } from '../../heist/kits.ts'
import { firstHeist, nextHeist } from '../../heist/model.ts'
import { archiveGuard, corps, planFor, type CorpKey } from '../../heist/plans.ts'
import { heistDeal, report } from '../../heist/setup.ts'
import { supported } from '../../registry.ts'

test('Each central reveals only its own briefing. Both reports describe the same Corp across all three jobs', () => {
  const combinations = new Set<string>()
  const roots = new Set<string>()
  for (const faction of Object.keys(corps) as CorpKey[]) for (let i = 0; i < 70; i++) {
    const seed = 'briefing/' + i
    const h = { ...firstHeist('docklands_pass', ([1, 2, 3] as const)[i % 3], 'subsidy', 'warehouse', 2), corp: faction }
    const warehouse = report(h, seed, ['hq'])
    const lab = nextHeist({ ...h, ...warehouse })
    const rd = report(h, seed, ['rd'])
    const plan = warehouse.dossier!.plan!, ice = rd.dossier!.ice!
    assert.deepEqual(warehouse.dossier, { plan })
    assert.deepEqual(rd.dossier, { ice })
    const finale = nextHeist({ ...lab, ...report(lab, seed, ['rd']) })
    assert.deepEqual(finale.dossier, { plan, ice })
    const { corp, setup } = heistDeal(finale, seed)
    const prep = heistDeal(h, seed)
    assert.deepEqual(corp, prep.corp)
    assert.deepEqual(corp, heistDeal(lab, seed).corp)
    assert.ok(corps[faction].plans.includes(plan))
    assert.equal(corp.identity, corps[faction].identity)
    assert.equal(planFor(finale)!.identity, corp.identity)
    assert.ok(supported.has(corp.identity))
    for (const central of ['hq', 'rd'] as const) {
      const guard = setup.servers!.find(s => s.id === central)?.ice![0] ?? null
      assert.equal(guard, finale.scouts![central])
    }
    const redirected = h.security === 3 && (plan === 'damage' || plan === 'rush')
    const guard = setup.servers!.find(s => s.id === 'archives')?.ice?.[0]
    assert.equal(!!guard, redirected)
    assert.equal(guard, archiveGuard(finale)?.ice)
    if (guard) {
      assert.equal(archiveGuard({ ...h, ...rd }), undefined)
      assert.equal(archiveGuard({ ...h, ...warehouse })?.ice, undefined)
      assert.equal(finale.scouts!.hq, null)
      assert.ok(!cards[guard].subtypes.includes(ice))
    }
    for (const sites of [prep.setup.servers!, setup.servers!]) {
      const remaining = { ...corp.cards }
      for (const s of sites) {
        for (const id of [...(s.ice ?? []), ...(s.root ?? [])]) assert.ok(--remaining[id] >= 0)
      }
    }
    const list = Object.entries(corp.cards).flatMap(([id, n]) => Array.from({ length: n }, () => cards[id]))
    assert.ok(list.every(c => supported.has(c.id) && c.side === 'corp' && corp.cards[c.id] <= c.copies))
    assert.ok(list.every(c => c.type !== 'agenda' || c.faction === 'neutral_corp' || c.faction === cards[corp.identity].faction))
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
    if (faction !== 'jinteki') assert.equal(cards[remote.ice![0]].faction, cards[corp.identity].faction)
    roots.add(remote.root![0])
    combinations.add(plan + '/' + ice)
  }
  assert.equal(combinations.size, 27)
  assert.equal(roots.size, 9)
})

test('The Warehouse adds a code gate on the bonus server in later NBN and Weyland heists', () => {
  for (const corp of ['nbn', 'weyland'] as const) {
    const start = (attempt: number) => ({ ...firstHeist('swift', 1, 'subsidy', 'warehouse', attempt), corp })
    const remote = (h: ReturnType<typeof firstHeist>) =>
      heistDeal(h, 'warehouse guards').setup.servers!.find(s => s.id === 'remote1')!.ice!
    const [extra, ...usual] = remote(start(2))
    assert.ok(cards[extra].subtypes.includes('code gate'))
    assert.deepEqual(usual, remote(start(1)))
    assert.deepEqual(usual, remote(nextHeist(start(2))))
  }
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
