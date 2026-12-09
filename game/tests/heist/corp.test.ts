import assert from 'node:assert/strict'
import test from 'node:test'
import { atRaid, toHeadquarters } from './finish.ts'
import { choose } from '../../ai.ts'
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { factions, masteryKits } from '../../heist/roster.ts'
import { drawCorp, drawOpponent, profile } from '../../heist/corp.ts'
import { pinSpare, runnerFor, sideboardFor, validGear } from '../../heist/kits.ts'
import { bank, emptyCollection, firstHeist, heistLevel, nextHeist, planHeist, runnerIds, validCollection } from '../../heist/model.ts'
import { archiveGuard, bossFor, corps, divisions, factionFor, factionKeys, lineups, planFor, relayGuards, type CorpKey, type Division } from '../../heist/plans.ts'
import { heistDeal, report } from '../../heist/setup.ts'
import { supported } from '../../registry.ts'

const rivals = factionKeys.flatMap(corp => lineups[corp].map(division => ({ corp, division })))

function briefingSeeds(division: Division) {
  const seeds = new Map<string, string>()
  for (let i = 0; i < 70; i++) {
    const seed = 'briefing/' + i
    const { plan, ice } = profile(seed, division)
    seeds.set(plan + '/' + ice, seed)
  }
  return seeds.values()
}

test('A fresh draw can reach every faction except the last opponent', () => {
  const factions = Object.keys(corps) as CorpKey[]
  for (const last of [undefined, ...factions]) {
    const results = new Set(Array.from({ length: 64 }, (_, i) => drawCorp('heist-draw/' + i, last)))
    assert.deepEqual(results, new Set(factions.filter(corp => corp !== last)))
  }
})

test('First contact introduces the original Corp, then each unseen identity before any repeat', () => {
  assert.equal(new Set(rivals.map(r => divisions[r.division].identity)).size, 12)
  for (const corp of factionKeys) {
    const seen = new Set<string>()
    const last = factionKeys.find(f => f !== corp)!
    for (let i = 0; i < 120; i++) {
      const seed = 'career/' + i
      const first = drawOpponent(seed, emptyCollection, last)
      assert.notEqual(first.corp, last)
      if (first.corp !== corp) continue
      assert.equal(first.division, corp)
      const c = { ...emptyCollection, attempts: 1, opposition: { [corp]: 0 as const } }
      const second = drawOpponent(seed, c, last)
      const third = drawOpponent(seed, { ...c, attempts: 2, opposition: { ...c.opposition, [second.division]: 1 as const } }, last)
      assert.deepEqual(new Set([corp, second.division, third.division]), new Set(lineups[corp]))
      const full = { ...c, attempts: 3, opposition: { ...c.opposition, [second.division]: 1 as const, [third.division]: 0 as const } }
      seen.add(drawOpponent(seed, full, last).division)
    }
    assert.deepEqual(seen, new Set(lineups[corp]))
  }
})

test('Files remember losses and best clears per identity, mastery counts distinct factions', () => {
  const start = { ...planHeist('docklands_pass', 1, 1), corp: 'jinteki' as const, division: 'jinteki' as const }
  const loss = { heist: start, winner: 'corp' as const, reason: 'Flatline' }
  assert.equal(bank(emptyCollection, { ...loss, heistAbandoned: true }), emptyCollection)
  const known = bank(emptyCollection, loss)
  assert.deepEqual(known.opposition, { jinteki: 0 })
  assert.ok(validCollection(known))
  for (const opposition of [{ unknown: 0 }, { au: -1 }, { au: 5 }, { au: '0' }, { au: 1, jinteki: 0 }])
    assert.ok(!validCollection({ ...known, opposition }))
  const first = toHeadquarters({ ...planHeist('docklands_pass', 1, 2), division: 'au' })
  const clear = bank(known, { heist: first, winner: 'runner' })
  const second = { ...first, division: 'untaian' as const, attempt: 3, security: 2 as const }
  const higher = bank(clear, { heist: second, winner: 'runner' })
  const lower = bank(higher, { heist: { ...second, attempt: 4, security: 1 }, winner: 'runner' })
  const later = bank(lower, { heist: { ...second, attempt: 5 }, winner: 'corp' })
  assert.deepEqual(later.opposition, { jinteki: 0, au: 1, untaian: 2 })
  assert.deepEqual(later.records, { 'criminal/jinteki': 2 })
  assert.deepEqual(masteryKits(later, 'criminal'), [])
  const rival = bank(later, { heist: { ...second, attempt: 6, corp: 'hb', division: 'hb' }, winner: 'runner' })
  assert.deepEqual(masteryKits(rival, 'criminal'), ['pan_weave'])
  assert.ok(validCollection(rival))
})

test('Security IV changes the commander and rezzes one guard without a head start on points', () => {
  for (const { corp: faction, division } of rivals) {
    const h = { ...planHeist('docklands_pass', 4, 4), corp: faction, division }
    const seed = 'rematch/' + faction
    const intel = report(h, seed, ['hq', 'rd'])
    const finale = toHeadquarters({ ...h, ...intel })
    const third = { ...finale, security: 3 as const }
    assert.deepEqual(intel, report(third, seed, ['hq', 'rd']))
    const normal = heistDeal(third, seed)
    const { corp, runner, setup } = heistDeal(finale, seed)
    const boss = bossFor(h)!
    assert.equal(heistLevel(h), 1)
    assert.equal(heistLevel(finale), 2)
    assert.equal(heistDeal(h, seed).corp.identity, normal.corp.identity)
    assert.equal(corp.identity, boss.identity)
    assert.equal(planFor(finale)!.identity, boss.identity)
    assert.notEqual(corp.identity, normal.corp.identity)
    assert.deepEqual(corp.cards, normal.corp.cards)
    assert.deepEqual(setup.servers, normal.setup.servers)
    const g = new Match(seed, corp, runner, { heist: finale, setup })
    const original = new Match(seed, normal.corp, runner, { heist: third, setup: normal.setup })
    assert.deepEqual(g.corp.hand.map(p => p.id), original.corp.hand.map(p => p.id))
    assert.equal(g.corp.hand.length, 5)
    assert.equal(g.corp.points, 0)
    assert.equal(g.handSize('corp'), 5)
    const view = g.project('runner')
    assert.deepEqual(view.corp.scored, [])
    const legacy = { ...finale, edition: 21 as const }
    const old = heistDeal(legacy, seed)
    const previous = new Match(seed, old.corp, runner, { heist: legacy, setup: old.setup })
    assert.equal(previous.corp.points, 1)
    assert.equal(previous.handSize('corp'), 7)
    assert.equal(previous.corp.scored[0].id, 'superconducting_hub')
    const active = view.servers.filter(s => s.ice.some(p => p.id && p.rezzed))
    assert.deepEqual(active.map(s => s.id), [faction === 'weyland' ? 'rd' : 'remote1'])
    assert.equal(view.servers.find(s => s.id === 'remote1')!.root[0].id, undefined)
    assert.equal(original.corp.scored.length, 0)
  }
})

test('Fortress and Memory Wipe scouts reveal a second ice class on both centrals at III and IV', () => {
  const h = { ...planHeist('swift', 3, 2), corp: 'weyland' as const }
  const hb = { ...h, corp: 'hb' as const }
  for (const seed of ['keep/0', 'keep/1', 'keep/4', 'core/2', 'core/3', 'core/4']) {
    const board = seed.startsWith('keep') ? h : hb
    const { dossier, scouts } = report(board, seed, ['hq', 'rd'])
    assert.equal(dossier?.plan, board.corp === 'hb' ? 'overwrite' : 'fortress')
    assert.equal(scouts.hq, scouts.rd)
    assert(!cards[scouts.hq!].subtypes.includes(dossier!.ice!))
    const finale = toHeadquarters(board)
    const { setup } = heistDeal(finale, seed)
    for (const id of ['hq', 'rd']) assert.deepEqual(setup.servers!.find(s => s.id === id)?.ice, [scouts.hq])
    const remote = setup.servers!.find(s => s.id === 'remote1')!
    assert(cards[remote.ice![0]].subtypes.includes(dossier!.ice!))
  }
  const wipe = heistDeal(hb, 'core/2').corp.cards
  assert.equal(wipe.nightmare_archive, 3)
  assert(!wipe.nico_campaign)
  assert.deepEqual(heistDeal(toHeadquarters(hb), 'core/2').corp.cards, wipe)
  for (const earlier of [{ ...hb, edition: 21, security: 2 }, { ...hb, edition: 5 }] as const)
    assert(!heistDeal(earlier, 'core/2').corp.cards.nightmare_archive)
  assert.deepEqual(report({ ...h, edition: 5 }, 'keep/0', ['hq', 'rd']).scouts, { hq: 'akhet', rd: 'flywheel' })
  const lower = report({ ...h, security: 2 }, 'keep/0', ['hq', 'rd'])
  assert.equal(Object.values(lower.scouts).filter(Boolean).length, 1)

  // Earth Station starts IV with Descent rezzed. Keep that wall in play
  // instead of using its optional self-return on the first Corp turn.
  const finale = toHeadquarters({ ...h, security: 4 })
  const { corp, runner, setup } = heistDeal(finale, 'keep/0')
  const g = new Match('keep/0/hq', corp, runner, { heist: finale, setup })
  for (let i = 0; i < 30; i++) {
    const side = g.actingSeat!, v = g.project(side)
    if (side === 'corp' && v.phase === 'action') break
    g.apply(side, choose(v, heistLevel(finale), {}))
  }
  const start = g.project('corp')
  assert.equal(start.phase, 'action')
  assert.equal(start.servers.find(s => s.id === 'rd')!.ice[0].id, 'descent')
})

test('Each central reveals only its own briefing. Both reports describe the same Corp across all raids and HQ', () => {
  const combinations = new Set<string>()
  const roots = new Set<string>()
  for (const { corp: faction, division } of rivals) for (const seed of briefingSeeds(division)) for (const security of [1, 2, 3, 4] as const) {
    const h = { ...planHeist('docklands_pass', security, 1), corp: faction, division }
    const warehouse = report(h, seed, ['hq'])
    const lab = nextHeist({ ...h, ...warehouse })
    const rd = report(h, seed, ['rd'])
    const plan = warehouse.dossier!.plan!, ice = rd.dossier!.ice!
    assert.deepEqual(Object.keys(warehouse.scouts), ['hq'])
    assert.deepEqual(Object.keys(rd.scouts), ['rd'])
    assert.deepEqual(warehouse.dossier, { plan })
    assert.deepEqual(rd.dossier, { ice })
    const third = nextHeist({ ...lab, ...report(lab, seed, ['rd']) })
    const finale = nextHeist(third)
    assert.deepEqual(finale.dossier, { plan, ice })
    const { corp, setup } = heistDeal(finale, seed)
    const prep = heistDeal(h, seed)
    assert.deepEqual(corp.cards, prep.corp.cards)
    if (security > 1) assert.deepEqual(prep.corp, heistDeal({ ...h, security: 1 }, seed).corp)
    assert.deepEqual(prep.corp, heistDeal(lab, seed).corp)
    assert.deepEqual(prep.corp, heistDeal(third, seed).corp)
    assert.ok(divisions[division].plans.some(p => p === plan))
    assert.equal(prep.corp.identity, divisions[division].identity)
    assert.equal(factionFor(prep.corp.identity), faction)
    assert.equal(corp.identity, bossFor(h)?.identity ?? prep.corp.identity)
    assert.equal(planFor(finale)!.identity, corp.identity)
    assert.ok(supported.has(corp.identity))
    for (const central of ['hq', 'rd'] as const) {
      const guard = setup.servers!.find(s => s.id === central)?.ice![0] ?? null
      assert.equal(guard, finale.scouts![central])
    }
    const redirected = h.security >= 3 && (plan === 'damage' || plan === 'rush')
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
    combinations.add(security + '/' + division + '/' + plan + '/' + ice)
  }
  assert.equal(combinations.size, 4 * 75)
  assert.equal(roots.size, 13)
})

test('A public agenda conceals its random outer guard and the Vault’s inner specialist until rez', () => {
  for (const { corp, division } of rivals) for (const job of ['warehouse', 'lab', 'relay', 'exchange', 'vault'] as const) {
    const h = { ...atRaid('swift', 1, 2, job), corp, division }
    const finale = toHeadquarters(h)
    const guards = new Set<string>(), layouts = new Set<string>()
    for (let n = 0; n < 24; n++) {
      const seed = 'public-guard/' + n
      const deal = heistDeal(h, seed)
      assert.deepEqual(deal.corp.cards, heistDeal(finale, seed).corp.cards)
      const remote = deal.setup.servers!.find(s => s.id === 'remote1')!
      const ice = remote.ice!
      const outer = ice.at(-1)!
      assert.ok(deal.corp.cards[outer] > 0)
      guards.add(outer)
      if (job === 'vault') {
        assert.ok(cards[ice[0]].subtypes.includes(report(h, seed, ['rd']).dossier!.ice!))
        const remaining = { ...deal.corp.cards }
        for (const server of deal.setup.servers!) {
          for (const id of [...(server.ice ?? []), ...(server.root ?? [])]) assert.ok(--remaining[id] >= 0)
        }
      }
      // Check every deal above, then exercise both seats once per distinct prize and guard layout.
      const layout = JSON.stringify([remote, deal.setup.corp])
      if (layouts.has(layout)) continue
      layouts.add(layout)
      const g = new Match(seed, deal.corp, deal.runner, { heist: h, setup: deal.setup })
      const v = g.project('runner')
      const prize = v.servers.find(s => s.id === 'remote1')!
      assert.equal(prize.ice.length, job === 'vault' ? 2 : 1)
      assert.ok(prize.ice.every(ice => !ice.id && !ice.rezzed))
      assert.deepEqual(g.project('corp').servers.find(s => s.id === 'remote1')!.ice.map(p => p.id), ice)
      assert.equal(prize.root[0].id, v.heist?.systemTarget?.id)
      assert.equal(cards[prize.root[0].id!].type, 'agenda')
      assert.equal(v.corp.credits, 9)
      assert.equal(v.heist?.plan, undefined)
      assert.equal(v.heist?.ice, undefined)
    }
    assert.equal(guards.size, 3)
  }
  const contract = atRaid('swift', 1, 3, 'warehouse', 'courier')
  const next = heistDeal(contract, 'courier')
  assert.equal(next.setup.corp?.readyIce, undefined)
  assert.equal(next.setup.corp?.credits, 9)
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

test('Relay and Evidence only reserve signature and pin, and use cards from the scouted deck', () => {
  for (const { corp, division } of rivals) for (let i = 0; i < 50; i++) {
    const seed = 'sites/' + i
    const h = { ...atRaid('swift', 2, 2, 'relay'), runner: runnerIds[i % runnerIds.length], corp, division }
    const relay = heistDeal(h, seed)
    const evidence = heistDeal(nextHeist(h, undefined, undefined, 'evidence'), seed)
    const [, , killer] = runnerFor(h).breakers
    assert.deepEqual(relay.setup.rig, [])
    assert.deepEqual(relay.setup.runner!.hand, [h.signature, sideboardFor(h)[0]])
    const custom = { ...h, sideboard: pinSpare(h, killer) }
    assert.deepEqual(heistDeal(custom, seed).setup.rig, [])
    assert.ok(heistDeal(custom, seed).setup.runner!.hand!.includes(killer))
    assert.equal(nextHeist(custom).gear, undefined)
    const lanes = relayGuards(report(h, seed, ['rd']).dossier!.ice!)
    for (const id of ['hq', 'rd', 'archives'] as const) {
      const ice = relay.setup.servers!.find(s => s.id === id)!.ice![0]
      assert.ok(cards[ice].subtypes.includes(lanes[id]))
    }
    assert.deepEqual(evidence.setup.rig, [])
    assert.deepEqual(evidence.setup.runner!.hand, [h.signature, sideboardFor(h)[0]])
    assert.deepEqual(relay.corp, evidence.corp)
    const [first, second] = evidence.setup.servers!.filter(s => s.id.startsWith('remote'))
    assert.equal(first.root!.length, 0)
    const prize = evidence.setup.systemCards!.find(p => p.lane === first.id)!
    assert.equal(cards[prize.id].type, 'agenda')
    assert.ok(cards[second.root![0]].trash != null)
    assert.ok(first.ice!.length && second.ice!.length)
    for (const { setup, corp } of [relay, evidence]) {
      const remaining = { ...corp.cards }
      for (const s of setup.servers!) {
        for (const id of [...(s.ice ?? []), ...(s.root ?? [])]) assert.ok(--remaining[id] >= 0)
      }
    }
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

test('Fresh Warehouse requires a paid install and a paid rez before its secret guard is public', () => {
  for (const runner of factions) {
    const h = { ...planHeist('docklands_pass', 1, 1), runner, corp: 'jinteki' as const }
    const seed = 'rainy-platform'
    h.sideboard = pinSpare(h, runnerFor(h).breakers[2])
    const d = heistDeal(h, seed)
    // Isolate the paid install even with Orca, without scripting the draws.
    d.setup.runner!.credits = 12
    const g = new Match(seed + '/warehouse', d.corp, d.runner, { heist: h, setup: d.setup })
    const view = () => g.project('runner')
    const prize = () => view().servers.find(s => s.id === 'remote1')!
    const killer = runnerFor(h).breakers[2]
    assert.deepEqual(view().rig, [])
    assert.ok(view().runner.hand.some(c => c.id === killer))
    assert.equal(prize().ice[0].id, undefined)
    assert.equal(prize().root[0].id, view().heist!.systemTarget!.id)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'keep')!.key)
    const before = view().runner
    g.apply('runner', view().actions.find(a => a.id === killer && a.kind === 'play')!.key)
    assert.equal(view().runner.credits, before.credits - cards[killer].cost!)
    assert.equal(view().runner.clicks, before.clicks - 1)
    assert.ok(view().rig.some(f => f.id === killer))
    g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'remote1')!.key)
    const window = g.project('corp')
    const rez = window.actions.find(a => a.kind === 'rez')!
    assert.ok(rez)
    assert.equal(prize().ice[0].id, undefined)
    g.apply('corp', rez.key)
    const revealed = prize().ice[0]
    assert.ok(revealed.rezzed && revealed.id)
    assert.equal(view().corp.credits, window.corp.credits - cards[revealed.id].cost!)
    assert.ok(view().heist!.intel.includes(revealed.id))
  }
})

test('Warehouse deals its advertised central classes without exposing the actual guard, even on a Courier contract', () => {
  for (const { corp, division } of rivals) {
    const gate = corp === 'nbn' || corp === 'hb'
    for (const h of [
      { ...planHeist('docklands_pass', 1, 1), corp, division },
      { ...atRaid('swift', 3, 4, 'warehouse', 'courier'), corp, division },
    ]) {
      const d = heistDeal(h, 'masked-guard')
      const g = new Match('masked-guard', d.corp, d.runner, { heist: h, setup: d.setup })
      const view = g.project('runner')
      assert.equal(view.phase, 'mulligan')
      assert.equal(view.runner.credits, 5)
      for (const [id, wanted] of [['hq', gate ? 'code gate' : 'barrier'], ['rd', gate ? 'barrier' : 'code gate'],
        ['archives', 'sentry']] as const) {
        const card = d.setup.servers!.find(s => s.id === id)!.ice![0]
        assert.ok(cards[card].subtypes.includes(wanted))
        assert.equal(view.servers.find(s => s.id === id)!.ice[0].id, undefined)
      }
      const previous = heistDeal({ ...h, edition: 14 }, 'masked-guard').setup
      assert.equal(previous.runner!.credits, 7)
      assert.ok(cards[previous.servers!.find(s => s.id === 'hq')!.ice![0]].subtypes.includes('barrier'))
    }
    const relay = { ...planHeist('swift', 1, 6, 'relay', 'dockworker'), corp }
    assert.equal(heistDeal(relay, 'relay-budget').setup.runner!.credits, 9)
  }
})
