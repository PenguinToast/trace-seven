import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { actions, move, reopen } from './driver.ts'
import { table, burst, card, choose, counters, ghost, hq, ids, installed, mode, next, pick, proceed, run } from './rigBoard.ts'

for (const id of ['chisel', 'physarum_entangler', 'pichacao', 'kyuban', 'saci', 'stowaway', 'slap_vandal',
  'trypano', 'parasite', 'egret', 'chromatophores', 'monkeywrench', 'flux_capacitor']) {
  test(id + ' offers only eligible hosts without revealing unrezzed ice', () => {
    const rezzed = id === 'egret' || id === 'parasite'
    const g = table([], { hand: [id], ice: ['wall_of_static', { id: 'ice_wall', rezzed: false }] })
    const [first, second] = g.servers[0].ice
    const install = actions(g).find(card(id))!
    assert.deepEqual(install.iceHosts, rezzed ? [first.uid] : [first.uid, second.uid])
    move(g, install)
    if (!rezzed) {
      assert.ok(!actions(g).some(card('ice_wall')))
      const outer = move(reopen(g), a => a.card === second.uid)
      assert.equal(installed(outer, id).host?.uid, second.uid)
      move(g, card('wall_of_static'))
    }
    assert.equal(installed(g, id).host, first)
  })
}

for (const id of ['egret', 'chromatophores']) {
  test(id + ' adds all three interface subtypes even to mythic ice', () => {
    const g = table(['corroder'], { hand: [id], ice: ['excalibur'] })
    choose(g, card(id), hq)
    for (const subtype of ['barrier', 'code gate', 'sentry']) assert.ok(g.subtype(g.servers[0].ice[0], subtype))
  })
}

for (const id of ['afterimage', 'baker', 'blackstone', 'corsair', 'dagger', 'dai_v', 'fawkes',
  'houdini', 'lampades', 'penrose', 'refractor', 'switchblade']) {
  test('Smart funding can reserve a stealth credit for ' + id, () => {
    const g = choose(table([id, 'corroder', ghost(2)], { ice: ['ice_wall'] }), hq, burst('corroder'))
    move(g, mode(0))
    assert.equal(installed(g, 'ghost_runner').counters.credit, 2)
    assert.equal(g.runner.credits, 23)
  })
}

for (const [id, refill] of [['cezve', 2], ['cloak', 1], ['mantle', 1], ['multithreader', 2]] as const) {
  test(id + ' funds a central break with an empty pool', () => {
    const g = table(['corroder'], { hand: [id], credits: cards[id].cost!, ice: ['ice_wall'] })
    move(g, card(id))
    assert.equal(installed(g, id).counters.credit, refill)
    choose(g, hq, burst('corroder'))
    assert.equal(installed(g, id).counters.credit, refill - 1)
    assert.equal(g.runner.credits, 0)
    assert.equal(g.run?.subs[0].by?.id, 'corroder')
  })
}

test('Pheromones refills according to its virus counters, spendable only at HQ', () => {
  const g = table([counters('pheromones', 'virus', 2), 'corroder'], { active: 'corp', credits: 0,
    ice: ['ice_wall'], sites: [{ id: 'rd', ice: ['ice_wall'] }] })
  choose(g, a => a.kind === 'credit', a => a.kind === 'end-turn')
  assert.equal(installed(g, 'pheromones').counters.credit, 2)
  assert.ok(!actions(move(reopen(g), run('rd'))).some(burst('corroder')))
  choose(g, hq, burst('corroder'))
  assert.equal(installed(g, 'pheromones').counters.credit, 1)
})

test('Sahasrara pays for a program install with no pool credits', () => {
  const g = table([], { hand: ['sahasrara', 'corroder'], credits: cards.sahasrara.cost! })
  choose(g, card('sahasrara'), card('corroder'))
  assert.equal(g.runner.credits, 0)
  assert.equal(installed(g, 'sahasrara').counters.credit, 0)
  assert.ok(installed(g, 'corroder'))
})

for (const id of ['azimat', 'paricia']) {
  test(id + ' funds part of the trash cost of an accessed asset', () => {
    const start = table([], { hand: [id], credits: cards[id].cost! + 2,
      sites: [{ id: 'remote1', root: [{ id: 'pad_campaign', rezzed: true }] }] })
    choose(start, card(id), run('remote1'), proceed)
    for (const trash of [true, false]) {
      const g = pick(reopen(start), trash ? 'trash' : 'leave')
      assert.equal(g.runner.credits, trash ? 0 : 2)
      assert.equal(installed(g, id).counters.credit, trash ? 0 : 2)
      assert.deepEqual(ids(g.corp.discard), trash ? ['pad_campaign'] : [])
    }
  })
}

for (const host of ['baba_yaga', 'dhegdheer', 'leprechaun', 'progenitor']) {
  test(host + ' changes the cost and memory of its hosted install as printed', () => {
    const id = host === 'progenitor' ? 'cache' : 'mimic'
    const initial = table([host], { hand: [id] })
    const memory = initial.memory()
    move(initial, card(id))
    for (const attach of [true, false]) {
      const g = pick(reopen(initial), attach ? '#target' : 'decline')
      assert.equal(installed(g, id).host?.id, attach ? host : undefined)
      assert.equal(g.memory(), memory + (attach && host !== 'baba_yaga' ? 0 : 1))
      assert.equal(g.runner.credits, 24 - cards[id].cost! + (attach && host === 'dhegdheer' ? 1 : 0))
    }
  })
}

test('Progenitor protects exactly one hosted virus from a purge', () => {
  const g = table([{ id: 'progenitor', hosted: [counters('imp', 'virus', 2)] }], { active: 'corp', clicks: 3 })
  move(next(g, 'action'), a => a.kind === 'purge')
  assert.equal(installed(g, 'imp').counters.virus, 1)
})

for (const id of ['creeper', 'crowbar', 'spike', 'shiv', 'gs_sherman_m3', 'gs_shrike_m2', 'gs_striker_m1', 'zu_13_key_master']) {
  test(id + ' uses zero memory with Sunny’s printed link', () => {
    for (const linked of [true, false]) {
      const identity = linked ? 'sunny_lebeau_security_specialist' : 'chaos_theory_wunderkind'
      const g = move(table([], { hand: [id], identity }), card(id))
      assert.equal(g.memory(), linked ? 0 : cards[id].memory)
      assert.ok(installed(g, id))
    }
  })
}

test('HQ success unlocks Bug and Tapwrm and takes two credits off Carmen', () => {
  const hand = ['bug', 'tapwrm', 'carmen']
  const g = table([], { hand })
  assert.ok(!actions(g).some(a => a.id === 'bug' || a.id === 'tapwrm'))
  const full = move(reopen(g), card('carmen'))
  pick(choose(g, hq, proceed), 'leave')
  choose(g, ...hand.map(card))
  assert.deepEqual(ids(g.rig), hand)
  assert.equal(g.runner.credits, full.runner.credits + 2)
})

test('Principia counts installed breakers for its price; K2CP Turbine boosts only non-AI breakers', () => {
  const g = table(['corroder', 'eater'], { hand: ['k2cp_turbine', 'principia'] })
  const nonAi = g.strength(installed(g, 'corroder'))
  const ai = g.strength(installed(g, 'eater'))
  move(g, card('k2cp_turbine'))
  assert.equal(g.strength(installed(g, 'corroder')), nonAi + 2)
  assert.equal(g.strength(installed(g, 'eater')), ai)
  const credits = g.runner.credits
  move(g, card('principia'))
  assert.equal(g.runner.credits, credits - cards.principia.cost! + 2)
})

for (const id of ['clot', 'chakana']) {
  test(id + ' blocks scoring a newly installed three-counter Atlas until purge', () => {
    const g = table([counters(id, 'virus', 3)], { active: 'corp', clicks: 4, sites: [{ id: 'remote1',
      root: [{ ...counters('project_atlas', 'advancement', 3), installed: 9 }] }] })
    move(g, a => a.kind === 'credit')
    assert.ok(!actions(g).some(a => a.kind === 'score'))
    choose(g, a => a.kind === 'purge', a => a.kind === 'score')
    assert.equal(g.corp.points, 2)
    assert.equal(!!installed(g, id), id === 'chakana')
  })
}

test('Diwan adds one to the paid Corp install, but only on the chosen server', () => {
  const initial = table([{ id: 'diwan', marks: { 'server:hq': 1 } }], { active: 'corp', corp: { hand: ['ice_wall'] } })
  for (const server of ['hq', 'rd']) {
    const g = move(reopen(initial), a => a.id === 'ice_wall' && a.server === server)
    assert.equal(g.corp.credits, server === 'hq' ? 11 : 12)
    assert.equal(g.servers.find(s => s.id === server)!.ice[0].id, 'ice_wall')
  }
})

test('Rook and Cat’s Cradle both raise the rez cost of a code gate', () => {
  const g = choose(table(['cats_cradle'], { ice: [{ id: 'yagura', rezzed: false, hosted: ['rook'] }] }), hq, card('yagura'))
  assert.equal(g.corp.credits, 8)
  assert.ok(g.servers[0].ice[0].rezzed)
})

test('Origami copies multiply each other’s hand-size bonus', () => {
  const g = table([], { hand: ['origami', 'origami'] })
  move(g, card('origami'))
  assert.equal(g.handSize('runner'), 6)
  move(g, card('origami'))
  assert.equal(g.handSize('runner'), 9)
})

test('Harbinger pays Endless Hunger by turning facedown and staying installed', () => {
  const g = table(['endless_hunger', 'harbinger'], { ice: ['ice_wall'] })
  choose(g, hq, card('endless_hunger'), card('harbinger'))
  assert.equal(installed(g, 'harbinger').faceup, false)
  assert.equal(g.runner.discard.length, 0)
  assert.ok(g.run?.subs[0].broken)
})

test('Ixodidae pays for the credit lost to Lamprey after HQ success', () => {
  const g = choose(table(['ixodidae', 'lamprey']), hq, proceed)
  assert.equal(g.corp.credits, 11)
  assert.equal(g.runner.credits, 25)
})

test('Monkeywrench weakens the host by two and other ice on its server by one', () => {
  const g = table([], { hand: ['monkeywrench'], ice: ['ice_wall', 'wall_of_static'], sites: [{ id: 'rd', ice: ['ice_wall'] }] })
  choose(g, card('monkeywrench'), card('wall_of_static'))
  assert.deepEqual(g.servers[0].ice.map(p => g.strength(p)), [0, 1])
  assert.equal(g.strength(g.servers.find(s => s.id === 'rd')!.ice[0]), 1)
})
