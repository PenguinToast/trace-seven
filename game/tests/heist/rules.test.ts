import assert from 'node:assert/strict'
import test from 'node:test'
import { supported } from '../../registry.ts'
import { cards, decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { equipmentFor, kits, poolFor, presets, runnerFor, runnerIds, validGear, validSideboard } from '../../heist/kits.ts'
import { firstHeist, nextHeist, offers, signatures, type Heist } from '../../heist/model.ts'
import { heistDeck, prepTurns } from '../../heist/rules.ts'
import { heistDeal, scout } from '../../heist/setup.ts'
import { add, exercise, install, start, step } from '../rulings/corpRulingsHelpers.ts'

const warehouse = firstHeist('docklands_pass', 2, 'subsidy', 'warehouse', 2)
const status = (g: Match) => g.project('runner').heist!

test('A heist shares one Corp list and puts its signature and latest loot in the first grip', () => {
  for (const [i, signature] of signatures.entries()) {
    const security = ([1, 2, 3] as const)[i % 3]
    let h = firstHeist(signature, security, 'subsidy', 'warehouse', i + 1)
    const first = heistDeal(h, 'one heist')
    for (;;) {
      const { corp, runner, setup } = heistDeal(h, 'one heist')
      assert.deepEqual(corp, first.corp)
      assert.equal(Object.values(runner.cards).reduce((a, b) => a + b), 30)
      const g = new Match('deal ' + h.job, corp, runner, { heist: h, setup })
      for (const id of [signature, ...h.loot.slice(-1)]) {
        assert.equal(runner.cards[id], id === 'jeitinho' ? 3 : 2)
        assert.ok(g.runner.hand.some(c => c.id === id))
      }
      assert.deepEqual(status(g).intel, [])
      if (h.job === 'hq') {
        assert.equal(g.goal, 7)
        assert.equal(g.runner.credits, 9)
        assert.ok(g.runner.hand.some(c => c.id === kits[signature].support[0]))
        const defended = g.servers.filter(s => s.ice.length && s.id !== 'remote1')
        assert.equal(defended.length, security - 1)
        assert.ok(defended.every(s => ['hq', 'rd', 'archives'].includes(s.id)))
        break
      }
      assert.equal(g.active, 'runner')
      assert.equal(g.turn, 1)
      assert.equal(g.runner.clicks, 4)
      assert.deepEqual(g.rig.map(c => c.id), h.attempt === 1 ? ['carmen', h.job === 'warehouse' ? 'makler' : 'sang_kancil'] : ['carmen'])
      h = nextHeist(h, offers(h)[0])
    }
  }
})

test('Refitting to the older pickup replaces both support cards and guarantees the focus at headquarters', () => {
  const h: Heist = { ...warehouse, edition: 2, job: 'hq', loot: ['chisel', 'conduit'], focus: 'chisel' }
  const { corp, runner, setup } = heistDeal(h, 'refit')
  for (const id of kits[h.signature].support) assert.equal(runner.cards[id], undefined)
  for (const id of [h.signature, ...h.loot, ...kits.chisel.support]) assert.equal(runner.cards[id], 2)
  const g = new Match('refit', corp, runner, { heist: h, setup })
  assert.deepEqual(g.runner.hand.slice(0, 3).map(c => c.id), [h.signature, 'chisel', kits.chisel.support[0]])
})

test('Every equipment pair starts installed alongside an unchanged signature kit and latest pickup', () => {
  const equipment = equipmentFor(warehouse)
  for (const [i, a] of equipment.entries()) {
    for (const b of equipment.slice(i + 1)) {
      if (!validGear([a, b], warehouse)) continue
      const signature = i % 2 ? 'swift' : 'jeitinho'
      const h: Heist = { ...warehouse, signature, job: 'hq', gear: [a, b], loot: ['chisel', 'conduit'] }
      const { runner, corp, setup } = heistDeal(h, 'tools')
      const g = new Match('tools', corp, runner, { heist: h, setup })
      assert.deepEqual(g.rig.map(c => c.id), h.gear)
      assert.deepEqual(g.runner.hand.slice(0, 3).map(c => c.id), [signature, 'conduit', kits[signature].support[0]])
      const spare = [...g.runner.hand, ...g.runner.deck]
      assert.equal(spare.length, 28)
      for (const id of ['carmen', 'makler', 'sang_kancil', 'mutual_favor']) assert.equal(spare.filter(c => c.id === id).length, 0)
      assert.equal(spare.filter(c => c.id === 'boomerang').length, 3)
      assert.equal(spare.filter(c => c.id === 'mayfly').length, 2)
      if (signature === 'jeitinho') assert.equal(spare.filter(c => c.id === signature).length, 3)
    }
  }
})

test('Loot preserves the starting kit, including room for three assassination agendas', () => {
  for (const signature of signatures) {
    const loot = signature === 'jeitinho' ? ['wake_implant_v2a_jrj', 'chisel'] : ['jeitinho']
    const { cards } = heistDeck({ edition: 2, signature, loot })
    assert.equal(Object.values(cards).reduce((a, b) => a + b), 30)
    assert.equal(cards.jeitinho, 3)
    assert.equal(cards.daily_casts, 2)
    for (const id of kits[signature].support) assert.equal(cards[id], 2)
    for (const id of loot) assert.equal(cards[id], id === 'jeitinho' ? 3 : 2)
    assert.equal(cards.side_hustle, undefined)
    assert.equal(cards.verbal_plasticity, loot.length === 1 ? 2 : undefined)
  }
  const legacy = heistDeck({ signature: 'docklands_pass', loot: ['bravado'] }).cards
  assert.equal(legacy.carpe_diem, 2)
  assert.equal(legacy.tailgate, undefined)
  assert.equal(legacy.bravado, 2)
})

// Isolate the scenario from random agenda accesses and identity abilities.
function game(heist = warehouse, heistIntel?: import('../../heist/plans.ts').IntelSetup) {
  const corp = { ...decks['starter-corp'], cards: { palisade: 40, urtica_cipher: 1 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('rules', corp, runner, { heist, setup: {
    heistIntel, servers: [{ id: 'remote1', root: ['urtica_cipher'] }],
  } })
  if (heist.job === 'hq') start(g)
  return g
}
function run(g: Match, server: string) {
  const a = g.project('runner').actions.find(o => o.kind === 'run' && o.server === server)!
  g.apply('runner', a.key)
  while (!g.winner) {
    const v = g.project(g.actingSeat)
    if (v.phase === 'action' || v.actions.some(o => o.mode === 'push')) break
    g.apply(v.side, (v.actions.find(o => o.kind === 'continue') ?? v.actions[0]).key)
  }
}
function endTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(o => ['credit', 'end-turn', 'continue'].includes(o.kind))
    g.apply(v.side, (a ?? v.actions[0]).key)
  }
}
function choose(g: Match, mode: 'extract' | 'push') {
  g.apply('runner', g.project('runner').actions.find(a => a.mode === mode)!.key)
}

test('Warehouse requires Archives before HQ and offers a safe exit after the run resolves', () => {
  const g = game()
  run(g, 'hq')
  assert.equal(status(g).progress, 0)
  run(g, 'archives')
  assert.deepEqual(status(g).targets, ['hq'])
  run(g, 'hq')
  assert.equal(g.run, undefined)
  assert.equal(status(g).progress, 2)
  choose(g, 'extract')
  assert.equal(g.winner, 'runner')
  assert.equal(status(g).bonus, false)
})

test('Any completed HQ or R&D breach scouts the finale, even out of order or off the job route', () => {
  const g = game()
  assert.deepEqual(status(g).scouted, [])
  run(g, 'rd')
  run(g, 'hq')
  run(g, 'hq')
  assert.deepEqual(status(g).scouted, ['rd', 'hq'])
  assert.equal(status(g).progress, 0)
  for (const h of [{ ...warehouse, edition: 2, security: 1 } as const, { ...warehouse, edition: undefined }])
    assert.equal(status(game(h)).scouted, undefined)
})

test('Separate scouting reports reveal only probed servers and match the opening HQ deal', () => {
  for (const security of [2, 3] as const) {
    const h = { ...warehouse, security }
    const seed = 'private package'
    const scouts = scout(h, seed, ['rd'])
    assert.deepEqual(Object.keys(scouts), ['rd'])
    const second = nextHeist({ ...h, scouts }, 'chisel')
    const reports = scout(second, seed, ['hq'])
    const { setup } = heistDeal(nextHeist(second), seed)
    for (const id of ['hq', 'rd'] as const) {
      const opening = setup.servers!.find(s => s.id === id)
      assert.equal(reports[id], opening?.ice?.[0] ?? null)
    }
  }
})

test('Alarm Clock can complete a Warehouse at turn start without spending another click', () => {
  const g = game()
  run(g, 'archives')
  install(g, 'alarm_clock')
  endTurn(g)
  endTurn(g)
  for (let i = 0; i < 10; i++) {
    const v = g.project(g.actingSeat)
    if (v.actions.some(a => a.mode === 'extract')) break
    assert.notEqual(v.phase, 'action')
    const a = v.actions.find(o => o.answer || o.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, a.key)
  }
  assert.equal(g.runner.clicks, 4)
  choose(g, 'extract')
  assert.equal(g.reason, 'Job complete')
})

test('Lab requires different turns, records only revealed ice, and gives first-timers an automatic exit', () => {
  const g = game(firstHeist('docklands_pass', 1, 'surveillance', 'lab', 1))
  run(g, 'rd')
  run(g, 'rd')
  assert.equal(status(g).progress, 1)
  assert.deepEqual(status(g).targets, [])
  assert.deepEqual(status(g).intel, ['palisade'])
  assert.deepEqual(g.project('corp').heist!.intel, [])
  endTurn(g)
  endTurn(g)
  run(g, 'rd')
  assert.equal(g.reason, 'Job complete')
})

test('An extra reward requires surviving the breach after committing to the remote', () => {
  for (const lethal of [true, false]) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    assert.deepEqual(status(g).targets, ['remote1'])
    if (lethal) g.servers.at(-1)!.root[0].counters.advancement = 4
    run(g, 'remote1')
    assert.equal(g.reason, lethal ? 'Flatline' : 'Bonus secured')
    assert.equal(status(g).bonus, !lethal)
  }
})

test('A winning steal grants the bonus only when it came from the committed server', () => {
  for (const server of ['remote1', 'rd']) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    g.runner.extraPoints = 5
    if (server === 'rd') add(g, 'offworld_office', 'deck')
    else install(g, 'offworld_office', server)
    run(g, server)
    assert.equal(g.reason, 'Agenda points')
    assert.equal(status(g).bonus, server === 'remote1')
  }
})

test('Lockdown loses the job even after committing to the bonus, but a last-click primary is safe', () => {
  for (const push of [false, true]) {
    const g = game()
    run(g, 'archives')
    if (push) {
      run(g, 'hq')
      choose(g, 'push')
    }
    while (g.turn < prepTurns) {
      endTurn(g)
      endTurn(g)
    }
    if (push) endTurn(g)
    else {
      while (g.runner.clicks > 1) step(g, 'credit')
      run(g, 'hq')
    }
    assert.equal(g.reason, push ? 'Lockdown' : 'Job complete')
  }
})

test('Subsidy discounts only the first ice per turn, and only at fortified headquarters', () => {
  const finale: Heist = { ...warehouse, job: 'hq' }
  for (const h of [warehouse, { ...finale, security: 1 } as const, finale]) {
    const g = game(h)
    const ice = g.corp.hand.slice(0, 2)
    exercise(g.install(ice[0], 'hq', Infinity))
    exercise(g.install(ice[1], 'rd', Infinity))
    g.corp.credits = 10
    for (const p of ice) exercise(g.rez(p))
    assert.equal(g.corp.credits, h === finale ? 6 : 4)
    endTurn(g)
    assert.equal(g.mod('rezCost', ice[0]), h === finale ? -2 : 0)
  }
})

test('Surveillance checks for a successful run at the end of each Runner turn', () => {
  const g = game({ ...warehouse, job: 'hq', rule: 'surveillance' })
  for (const breach of [false, true, false]) {
    endTurn(g)
    const before = g.corp.credits
    if (breach) run(g, 'archives')
    endTurn(g)
    assert.equal(g.corp.credits, before + (breach ? 0 : 2))
  }
})

test('Each faction can rebuild six slots across jobs while keeping its signature, loot and pinned card', () => {
  for (const runner of runnerIds) for (const signature of signatures) {
    let h: Heist = { ...firstHeist(signature, 3, 'surveillance', 'warehouse', 2), runner }
    const kit = runnerFor(h)
    assert.ok([kit.identity, ...kit.breakers, ...kit.personal].every(id => cards[id].faction === runner))
    for (;;) {
      if (h.job === 'hq') h.gear = [kit.breakers[1], 'dreamnet']
      for (const ids of Object.values(presets(h))) {
        assert.ok(validSideboard(ids, h))
        const job = { ...h, sideboard: ids }
        const { runner: deck, setup } = heistDeal(job, 'presets')
        assert.equal(deck.identity, kit.identity)
        assert.equal(Object.values(deck.cards).reduce((a, b) => a + b), 30)
        assert.ok(Object.entries(deck.cards).every(([id, n]) => supported.has(id) && n > 0 && n <= cards[id].copies))
        const placed = { ...deck.cards }
        for (const id of [...setup.rig!, ...setup.runner!.hand!]) assert.ok(--placed[id] >= 0)
        assert.ok(setup.runner!.hand!.includes(ids[0]))
        assert.ok(setup.runner!.hand!.length <= 5)
      }
      if (h.job === 'hq') break
      const pick = offers(h)[0]
      h = nextHeist(h, pick)
      for (const id of kits[pick].support) assert.ok(poolFor(h).includes(id))
    }
  }
  assert.ok(!validSideboard(Array(6).fill('tailgate'), warehouse))
  assert.ok(!validSideboard(presets(warehouse).signature, { ...warehouse, edition: 4 }))
})

test('Only earned plan information reaches the Runner pilot at headquarters', () => {
  const h = nextHeist(nextHeist(warehouse))
  const { corp, runner, setup } = heistDeal(h, 'intel')
  const board = (heist: Heist) => new Match('intel', corp, runner, { heist, setup })
  assert.equal(status(board(h)).plan, undefined)
  const informed = board({ ...h, dossier: { plan: 'damage' } })
  assert.equal(status(informed).plan, 'damage')
  assert.equal(informed.project('corp').heist?.plan, undefined)
})

test('A live breach reveals just its own report before the risk choice, including after a restart', () => {
  const { heistIntel } = heistDeal(warehouse, 'live reports').setup
  assert.ok(heistIntel)
  const g = game(warehouse, heistIntel)
  assert.equal(status(g).scouts, undefined)
  run(g, 'rd')
  const first = status(g)
  assert.equal(first.ice, heistIntel.profile.ice)
  assert.equal(first.plan, undefined)
  run(g, 'archives')
  run(g, 'hq')
  assert.ok(g.project('runner').actions.some(a => a.mode === 'push'))
  assert.deepEqual(first.scouts, { rd: heistIntel.guards.rd })
  assert.equal(status(g).plan, heistIntel.profile.plan)
  assert.equal(g.project('corp').heist!.plan, undefined)
  assert.equal(g.project('corp').heist!.scouts, undefined)

  const finished = { ...warehouse, dossier: heistIntel.profile, scouts: status(g).scouts }
  // Reconstructing a finished game must start with only the intel earned BEFORE it.
  assert.equal(status(game(finished, heistIntel)).plan, undefined)
  const next = nextHeist(finished)
  const known = heistDeal(next, 'live reports').setup.heistIntel
  assert.deepEqual(status(game(next, known)).scouts, finished.scouts)
})
