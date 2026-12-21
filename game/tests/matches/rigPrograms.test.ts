import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { move, actions, reopen } from './driver.ts'
import {
  table, accesses, beginTurn, burst, card, choose, counters, ghost,
  hq, ids, installed, mode, next, pick, proceed, run,
} from './rigBoard.ts'

const initial = {
  virus: { botulus: 1, cache: 3, cordyceps: 2, fermenter: 1, hantu: 2, hivemind: 1, imp: 2, tranquilizer: 1 },
  power: { coalescence: 2, malandragem: 2, cerberus_cuj_0_h3: 4, cerberus_lady_h1: 4, cerberus_rex_h2: 4, d4v1d: 3, devadatta_drone: 2,
    hyperbaric: 1, lampades: 3, lobisomem: 1, nga: 3, nyashia: 3, overmind: 4, propeller: 4, revolver: 6 },
}
for (const [kind, loaded] of Object.entries(initial)) for (const [id, n] of Object.entries(loaded)) {
  test(id + ' starts with ' + n + ' ' + kind + ' counters on a paid install', () => {
    const g = move(table([], { hand: [id], ice: ['ice_wall'] }), card(id))
    assert.equal(g.runner.credits, 24 - cards[id].cost!)
    assert.equal(installed(g, id).counters[kind], n)
    if (id === 'tranquilizer') assert.equal(installed(g, id).host?.id, 'ice_wall')
  })
}

test('Begemot takes core damage on install; Living Mural gains strength from threat four', () => {
  const g = table([], { hand: ['living_mural', 'begemot', 'diesel'], ice: ['rototurret'],
    corp: { scored: ['send_a_message', 'project_atlas'] } })
  choose(g, card('living_mural'), card('begemot'))
  assert.equal(g.strength(installed(g, 'living_mural')), 4)
  assert.equal(g.strength(installed(g, 'begemot')), 3)
  assert.deepEqual(ids(g.runner.discard), ['diesel'])
})

for (const [id, kind, rate, trash, click] of [
  ['consume', 'virus', 2, false, true], ['fermenter', 'virus', 2, true, true],
  ['bankroll', 'credit', 1, true, false], ['gorman_drip_v1', 'virus', 1, true, true],
] as const) {
  test(id + ' cashes out all three counters', () => {
    const g = move(table([counters(id, kind, 3)]), card(id))
    assert.equal(g.runner.credits, 24 + 3 * rate)
    assert.equal(g.runner.clicks, click ? 3 : 4)
    assert.equal(!!installed(g, id), !trash)
    assert.ok(!installed(g, id)?.counters[kind])
  })
}

test('Upya buys a net click and Magnum Opus uses it to earn two credits', () => {
  const g = choose(table([counters('upya', 'power', 3), 'magnum_opus']), card('upya'), card('magnum_opus'))
  assert.equal(g.runner.credits, 26)
  assert.equal(g.runner.clicks, 4)
  assert.ok(!installed(g, 'upya').counters.power)
})

for (const id of ['study_guide', 'hyperbaric', 'crypsis']) {
  test(id + ' adds a permanent counter at its action cost', () => {
    const g = table([id])
    const paid = id !== 'crypsis'
    const power = g.strength(installed(g, id))
    move(g, a => a.id === id && (paid || a.dynamic !== 'pump'))
    assert.equal(installed(g, id).counters[paid ? 'power' : 'virus'], 1)
    assert.equal(g.strength(installed(g, id)), power + (paid ? 1 : 0))
    assert.equal(g.runner.credits, paid ? 22 : 24)
    assert.equal(g.runner.clicks, paid ? 4 : 3)
  })
}

test('Cache can spend either counter with Hivemind active', () => {
  const start = move(table([counters('cache', 'virus', 1), counters('hivemind', 'virus', 1)]), card('cache'))
  for (const source of ['cache', 'hivemind']) {
    const g = move(reopen(start), card(source))
    assert.equal(g.runner.credits, 25)
    assert.equal(installed(g, source).counters.virus, 0)
  }
})

for (const id of ['devadatta_drone', 'nyashia', 'exer']) {
  test(id + ' grants the extra R&D access for the applicable cost', () => {
    const paid = id !== 'exer'
    const start = choose(table([paid ? counters(id, 'power', 2) : id]), run('rd'), proceed)
    for (const n of paid ? [0, 1] : [1]) {
      const g = reopen(start)
      if (paid) {
        move(g, mode(n))
        assert.equal(installed(g, id).counters.power, 2 - n)
      }
      for (let i = 0; i <= n; i++) pick(g, 'leave')
      assert.equal(accesses(g).length, 1 + n)
    }
  })
}

for (const id of ['imp', 'lampades', 'gourmand']) {
  test(id + ' can trash an accessed asset and charge both Audrey and Gravedigger', () => {
    const count = id === 'imp' ? 'virus' : 'power'
    const g = table(['audrey_v2', 'gravedigger', id === 'gourmand' ? id : counters(id, count, 2), ghost(3)],
      { sites: [{ id: 'remote1', root: [{ id: 'pad_campaign', rezzed: true }] }] })
    choose(g, run('remote1'), proceed)
    pick(g, '#target')
    assert.deepEqual(ids(g.corp.discard), ['pad_campaign'])
    assert.equal(installed(g, 'audrey_v2').counters.virus, 1)
    assert.equal(installed(g, 'gravedigger').counters.virus, 1)
    assert.equal(installed(g, 'ghost_runner').counters.credit, id === 'lampades' ? 1 : 3)
    if (id === 'gourmand') assert.deepEqual(ids(g.runner.hand), ['sure_gamble'])
    else assert.equal(installed(g, id).counters[count], 1)
    move(g, card('gravedigger'))
    assert.ok(ids(g.corp.discard).includes('hedge_fund'))
    assert.equal(installed(g, 'gravedigger').counters.virus, 0)
  })
}

for (const id of ['diwan', 'ixodidae', 'exer', 'lamprey', 'clot', 'tapwrm']) {
  test('Purging expels ' + id + ' while leaving an ordinary virus installed', () => {
    const g = move(next(table([id, counters('cache', 'virus', 3)], { active: 'corp', clicks: 3 }), 'action'), a => a.kind === 'purge')
    assert.deepEqual(ids(g.runner.discard), [id])
    assert.ok(!installed(g, 'cache').counters.virus)
  })
}

for (const [id, site] of [
  ['leech', 'archives'], ['datasucker', 'archives'], ['hemorrhage', 'archives'], ['davinci', 'archives'],
  ['chakana', 'rd'], ['deep_thought', 'rd'], ['pheromones', 'hq'],
]) {
  test('A successful ' + site + ' run charges ' + id, () => {
    const g = choose(table([id]), run(site), proceed)
    if (id === 'davinci') next(g, 'action')
    assert.equal(installed(g, id).counters[id === 'davinci' ? 'power' : 'virus'], 1)
  })
}

test('Sneakdoor changes success to HQ, triggering Lamprey', () => {
  const g = choose(table(['sneakdoor_beta', 'lamprey']), card('sneakdoor_beta'), proceed)
  assert.equal(accesses(g)[0].from, 'hq')
  assert.equal(g.corp.credits, 11)
})

test('Gorman Drip charges on basic credit and draw; Tapwrm pays for complete sets of five', () => {
  const g = table(['tapwrm', 'gorman_drip_v1'], { active: 'corp', clicks: 2 })
  choose(g, a => a.kind === 'credit', a => a.kind === 'draw', a => a.kind === 'end-turn')
  assert.equal(installed(g, 'gorman_drip_v1').counters.virus, 2)
  assert.equal(g.runner.credits, 26)
})

for (const [id, bonus, price] of [
  ['afterimage', 2, 1], ['dagger', 5, 1], ['refractor', 3, 1], ['switchblade', 7, 1], ['penrose', 3, 1],
  ['blackat', 2, 2], ['blackstone', 4, 3], ['houdini', 4, 2],
] as const) {
  test(id + ' spends one stealth credit and pays any balance from the pool', () => {
    const g = move(table([id, ghost(1)], { ice: ['ice_wall'] }), hq)
    const before = g.strength(installed(g, id))
    move(g, a => a.id === id && a.dynamic === 'pump')
    if (id === 'blackat') {
      const regular = move(reopen(g), mode(0))
      assert.equal(regular.strength(installed(regular, id)), before + 1)
      assert.equal(regular.runner.credits, 22)
      move(g, mode(1))
    }
    assert.equal(g.strength(installed(g, id)), before + bonus)
    assert.equal(g.runner.credits, 25 - price)
    assert.ok(!installed(g, 'ghost_runner'))
  })
}

test('Threat four enables Pressure Spike’s larger boost once per run', () => {
  const id = 'pressure_spike'
  const g = move(table([id], { ice: ['ice_wall'], corp: { scored: ['send_a_message', 'project_atlas'] } }), hq)
  const before = g.strength(installed(g, id))
  move(g, a => a.dynamic === 'pump' && a.label.includes('+9'))
  assert.equal(g.strength(installed(g, id)), before + 9)
  assert.equal(g.runner.credits, 22)
  assert.ok(!actions(g).some(a => a.label.includes('+9')))
})

test('Faust and Propeller buy strength with a grip card and power counter', () => {
  const g = move(table(['faust', counters('propeller', 'power', 3)], { hand: ['diesel'], ice: ['ice_wall'] }), hq)
  for (const id of ['faust', 'propeller']) {
    const before = g.strength(installed(g, id))
    move(g, a => a.id === id && a.dynamic === 'pump')
    if (id === 'faust') move(g, card('diesel'))
    assert.equal(g.strength(installed(g, id)), before + 2)
  }
  assert.equal(installed(g, 'propeller').counters.power, 2)
  assert.deepEqual(ids(g.runner.discard), ['diesel'])
  assert.equal(g.runner.credits, 24)
})

for (const id of ['datasucker', 'leech', 'wyrm', 'corsair']) {
  test(id + ' lowers the encountered barrier’s strength until the encounter ends', () => {
    const rig = id === 'corsair' ? [id, ghost(2)] : (id === 'datasucker' || id === 'leech') ? [counters(id, 'virus', 1)] : [id]
    const g = move(table(rig, { ice: ['ice_wall'] }), hq)
    const ice = g.servers[0].ice[0]
    move(g, card(id))
    assert.equal(g.strength(ice), id === 'corsair' ? -2 : 0)
    if (id === 'corsair') assert.equal(installed(g, 'ghost_runner').counters.credit, 1)
    if (id === 'datasucker') assert.equal(installed(g, id).counters.virus, 0)
    assert.equal(g.runner.credits, id === 'wyrm' ? 23 : 24)
    move(g, proceed)
    assert.equal(g.strength(ice), 1)
  })
}

test('D4v1d spends a power counter on a chosen row of high-strength ice', () => {
  const g = choose(table([counters('d4v1d', 'power', 3)], { ice: ['wall_of_thorns'] }), hq, card('d4v1d'))
  move(g, a => a.subIndex === 1)
  assert.equal(installed(g, 'd4v1d').counters.power, 2)
  assert.deepEqual(g.run?.subs.map(s => !!s.broken), [false, true])
})

for (const [id, ice] of [['abagnale', 'yagura'], ['lustig', 'rototurret'], ['demara', 'ice_wall']]) {
  test(id + ' sacrifices itself to bypass with no strength payment', () => {
    const g = choose(table([id], { ice: [ice] }), hq, a => a.label.includes('Bypass'))
    assert.equal(g.runner.credits, 24)
    assert.equal(g.run?.phase, 'movement')
    assert.deepEqual(ids(g.runner.discard), [id])
  })
}

for (const [id, ice] of [['golden', 'rototurret'], ['saker', 'ice_wall'], ['peregrine', 'yagura'], ['crescentus', 'ice_wall']]) {
  test(id + ' derezzes fully broken ice, paying its return or trash cost', () => {
    const trash = id === 'crescentus'
    const g = table(trash ? [id, 'corroder'] : [id], { ice: [ice] })
    choose(g, hq, burst(trash ? 'corroder' : id))
    const credits = g.runner.credits
    move(g, a => a.id === id && a.label.includes('Derez'))
    assert.equal(g.servers[0].ice[0].rezzed, false)
    assert.deepEqual(ids(trash ? g.runner.discard : g.runner.hand), [id])
    assert.equal(g.runner.credits, credits - (trash ? 0 : 2))
  })
}

test('Flux Capacitor can charge a program after breaking the first subroutine on its host', () => {
  const g = table(['corroder', counters('revolver', 'power', 1)], {
    ice: [{ id: 'ice_wall', hosted: ['flux_capacitor'] }],
  })
  choose(g, hq, burst('corroder'))
  const no = pick(reopen(g), 'decline')
  assert.equal(installed(no, 'revolver').counters.power, 1)
  move(g, card('revolver'))
  assert.equal(installed(g, 'revolver').counters.power, 2)
})

test('Matryoshka turns a copy faceup and can add a second uninstalled copy', () => {
  const id = 'matryoshka'
  const g = table([{ id, hosted: [{ id, faceup: false }] }], { active: 'corp', hand: [id] })
  assert.ok(!g.runner.other[0].faceup)
  choose(g, a => a.kind === 'credit', a => a.kind === 'end-turn', a => a.label.includes('Host a copy'))
  assert.deepEqual(ids(g.rig), [id])
  assert.deepEqual(ids(g.runner.other), [id, id])
  assert.ok(g.runner.other.every(p => p.faceup && p.host === g.rig[0]))
})

test('Scheherazade pays only for a program installed on it', () => {
  const start = move(table(['scheherazade'], { hand: ['cache'] }), card('cache'))
  for (const host of [true, false]) {
    const g = pick(reopen(start), host ? '#target' : 'decline')
    assert.equal(g.runner.credits, host ? 24 : 23)
    assert.equal(!!installed(g, 'cache').host, host)
  }
})

test('At turn start Read Write Share can exchange a facedown grip card for a draw', () => {
  const g = table(['read_write_share'], { active: 'corp', hand: ['diesel'] })
  choose(g, a => a.kind === 'credit', a => a.kind === 'end-turn')
  const skip = pick(reopen(g), 'decline')
  assert.deepEqual(ids(skip.runner.hand), ['diesel'])
  move(g, card('diesel'))
  assert.deepEqual(ids(g.runner.hand), ['sure_gamble'])
  assert.equal(g.runner.other[0].faceup, false)
})

test('The Runner turn charges time-based programs and identifies one central mark', () => {
  for (const id of ['botulus', 'parasite', 'fermenter', 'incubator', 'trope']) {
    const onIce = id === 'botulus' || id === 'parasite'
    const g = onIce ? beginTurn([], [{ id: 'wall_of_static', hosted: [id] }]) : beginTurn([id])
    assert.equal(installed(g, id).counters[id === 'trope' ? 'power' : 'virus'], 1)
  }
  const g = beginTurn(['tunnel_vision'])
  assert.equal(['rd', 'hq', 'archives'].filter(s => g.flags['mark:' + s]).length, 1)
})

test('An extra virus transferred by Incubator immediately destroys a vulnerable host', () => {
  for (const id of ['trypano', 'parasite']) {
    const g = table([counters('incubator', 'virus', 1)], {
      ice: [{ id: 'ice_wall', hosted: [counters(id, 'virus', id === 'trypano' ? 4 : 0)] }],
    })
    move(g, card('incubator'))
    assert.deepEqual(ids(g.corp.discard), ['ice_wall'])
    assert.deepEqual(new Set(ids(g.runner.discard)), new Set(['incubator', id]))
  }
})

test('Cordyceps swaps ice after paying the counter from Hivemind', () => {
  const g = table([counters('cordyceps', 'virus', 1), counters('hivemind', 'virus', 1), 'corroder'],
    { ice: ['ice_wall'], sites: [{ id: 'rd', ice: ['rototurret', 'vanilla'] }] })
  choose(g, hq, burst('corroder'), proceed, card('ice_wall'), card('rototurret'), card('hivemind'))
  assert.equal(installed(g, 'hivemind').counters.virus, 0)
  assert.equal(installed(g, 'cordyceps').counters.virus, 1)
  assert.deepEqual(ids(g.servers[0].ice), ['rototurret'])
})

test('Aumakua earns separate counters for Snitch’s exposure and an untouched access', () => {
  const g = table(['aumakua', 'snitch'], { ice: [{ id: 'ice_wall', rezzed: false }] })
  choose(g, hq, a => a.answer === true, a => a.answer === false)
  assert.equal(installed(g, 'aumakua').counters.virus, 1)
  pick(next(g, 'access-card'), 'leave')
  assert.equal(installed(g, 'aumakua').counters.virus, 2)
})

test('Saci pays on rez and derez while Collective Consciousness draws only on rez', () => {
  const g = table(['collective_consciousness', 'saker'], { ice: [{ id: 'ice_wall', rezzed: false, hosted: ['saci'] }] })
  choose(g, hq, card('ice_wall'), card('saci'))
  assert.equal(g.runner.credits, 27)
  assert.deepEqual(ids(g.runner.hand), ['sure_gamble'])
  move(g, burst('saker'))
  const before = g.runner.credits
  move(g, a => a.label.includes('Derez'))
  assert.equal(g.runner.credits, before + 1)
  assert.deepEqual(ids(g.runner.hand), ['sure_gamble', 'saker'])
})

test('Kyuban pays on passing the ice while Stowaway waits for success', () => {
  const g = table(['corroder'], { ice: [{ id: 'ice_wall', hosted: ['kyuban', 'stowaway'] }] })
  choose(g, hq, burst('corroder'))
  assert.equal(g.runner.credits, 25)
  move(g, proceed)
  assert.equal(g.runner.credits, 27)
})

test('Jacking out earns an Au Revoir credit and trashes a Mayfly used during the run', () => {
  const g = choose(table(['mayfly', 'au_revoir'], { ice: ['ice_wall'] }), hq, burst('mayfly'))
  assert.equal(g.runner.credits, 23)
  move(g, a => a.kind === 'jack-out')
  assert.equal(g.runner.credits, 24)
  assert.deepEqual(ids(g.runner.discard), ['mayfly'])
})

test('Reaver draws for the first installed card trashed but not the second', () => {
  const g = table(['reaver', 'fermenter', 'fermenter'])
  choose(g, card('fermenter'), card('fermenter'))
  assert.deepEqual(ids(g.runner.hand), ['sure_gamble'])
  assert.deepEqual(ids(g.runner.discard), ['fermenter', 'fermenter'])
})

test('Nanuq leaves the game regardless of which seat takes the agenda', () => {
  const scored = table(['nanuq'], { active: 'corp',
    sites: [{ id: 'remote1', root: [counters('project_atlas', 'advancement', 3)] }] })
  move(scored, a => a.kind === 'score')
  const stolen = choose(table(['nanuq'], { corp: { hand: ['project_atlas'] } }), hq, proceed)
  pick(stolen, 'steal')
  for (const g of [scored, stolen]) {
    assert.ok(!installed(g, 'nanuq'))
    assert.deepEqual(ids(g.runner.other), ['nanuq'])
    assert.ok(g.runner.other[0].marks.removed)
  }
})

test('End of turn returns Chameleon, clears Mammon and trashes an unused Algernon bonus', () => {
  const g = table(['chameleon', counters('mammon', 'power', 2)], { clicks: 1 })
  choose(g, a => a.kind === 'credit', a => a.kind === 'end-turn', card('mammon'))
  assert.deepEqual(ids(g.runner.hand), ['chameleon'])
  assert.equal(installed(g, 'mammon').counters.power, 0)
  const algernon = move(beginTurn(['algernon']), a => a.answer === true)
  for (let i = 0; i < 5; i++) move(algernon, a => a.kind === 'credit')
  move(algernon, a => a.kind === 'end-turn')
  assert.deepEqual(ids(algernon.runner.discard), ['algernon'])
})

test('Coalescence and Rezeki supply credits during the turn and at its start', () => {
  const g = beginTurn(['rezeki'])
  assert.equal(g.runner.credits, 25)
  const pay = move(table([counters('coalescence', 'power', 1)]), card('coalescence'))
  assert.equal(pay.runner.credits, 26)
  assert.equal(installed(pay, 'coalescence').counters.power, 0)
})

test('Tranquilizer derezzes at three; Chisel destroys its host at zero strength', () => {
  const g = beginTurn([], [{ id: 'ice_wall', hosted: [counters('tranquilizer', 'virus', 2)] }])
  assert.ok(!g.servers[0].ice[0].rezzed)
  assert.equal(installed(g, 'tranquilizer').counters.virus, 3)
  const broken = move(table([], { ice: [{ id: 'ice_wall', hosted: [counters('chisel', 'virus', 1)] }] }), hq)
  assert.deepEqual(ids(broken.corp.discard), ['ice_wall'])
  assert.deepEqual(ids(broken.runner.discard), ['chisel'])
})

test('Hush attaches to rezzed ice and blanks its extra strength against a rig with no fracter', () => {
  const g = table([], { hand: ['hush'], ice: ['wraparound'] })
  const target = g.servers[0].ice[0]
  assert.equal(g.strength(target), 7)
  move(g, card('hush'))
  assert.equal(installed(g, 'hush').host, target)
  assert.equal(g.strength(target), 0)
})

test('Self-modifying Code costs two and trashes itself even on a failed search', () => {
  const start = move(table(['self_modifying_code'], { deck: ['mimic', 'diesel'] }), card('self_modifying_code'))
  for (const find of [true, false]) {
    const g = pick(reopen(start), find ? '#target' : 'decline')
    assert.deepEqual(ids(g.runner.discard), ['self_modifying_code'])
    assert.equal(g.runner.credits, find ? 19 : 22)
    assert.equal(!!installed(g, 'mimic'), find)
  }
})

test('Consume chooses how many simultaneous trash rewards to collect before Apocalypse flips it', () => {
  const start = move(table(['consume'], {
    hand: ['apocalypse'], ice: ['ice_wall', 'yagura'], flags: { 'success:hq': 1, 'success:rd': 1, 'success:archives': 1 },
  }), card('apocalypse'))
  for (const n of [0, 1, 2]) {
    const g = move(reopen(start), mode(n))
    assert.equal(g.rig[0].counters.virus ?? 0, n)
    assert.ok(!g.rig[0].faceup)
    assert.equal(g.corp.discard.length, 2)
  }
})

test('Heliamphora replaces an access for free while Cupellation pays to host during access', () => {
  const start = choose(table(['heliamphora'], { corp: { discard: ['hedge_fund'] } }), run('archives'), proceed)
  for (const take of [true, false]) {
    const g = move(reopen(start), a => a.answer === take)
    assert.equal(g.corp.discard.length, take ? 0 : 1)
    assert.equal(g.corp.other[0]?.host?.id, take ? 'heliamphora' : undefined)
    assert.equal(g.runner.credits, 24)
  }
  const g = choose(table(['cupellation']), hq, proceed, a => a.accessSource === 'cupellation')
  assert.equal(g.corp.other[0].host?.id, 'cupellation')
  assert.equal(g.runner.credits, 23)
})

test('Purging Heliamphora and Physarum returns hosted cards to Archives and trashes two cards from HQ', () => {
  const g = table([{ id: 'heliamphora', hosted: ['pad_campaign'] }], {
    active: 'corp', clicks: 3, ice: [{ id: 'ice_wall', hosted: ['physarum_entangler'] }],
    corp: { hand: ['yagura', 'hedge_fund', 'ice_wall'] },
  })
  choose(g, a => a.kind === 'purge', card('heliamphora'))
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.corp.discard.length, 3)
  assert.ok(ids(g.corp.discard).includes('pad_campaign'))
  assert.equal(g.runner.discard.length, 2)
  assert.equal(g.servers[0].ice[0].id, 'ice_wall')
})

test('Malandragem can spend one power on a weak barrier or stay in the encounter', () => {
  const start = move(table([counters('malandragem', 'power', 2)], { ice: ['ice_wall'] }), hq)
  for (const take of [true, false]) {
    const g = move(reopen(start), mode(take ? 'spend' : 'decline'))
    assert.equal(installed(g, 'malandragem').counters.power, take ? 1 : 2)
    assert.equal(g.run?.phase, take ? 'movement' : 'encounter-ice')
  }
})

for (const id of ['reboot_faust', 'audrey_v2', 'hantu']) {
  test(id + ' pays its printed non-credit boost cost', () => {
    const count = id === 'hantu' ? 0 : id === 'audrey_v2' ? 1 : 3
    const hand = ['diesel', 'dirty_laundry', 'sure_gamble', 'mimic']
    const g = move(table([count ? id : counters(id, 'virus', 1)], { hand, ice: ['ice_wall'] }), hq)
    const before = g.strength(installed(g, id))
    move(g, a => a.label.includes('strength'))
    for (let i = 0; i < count; i++) move(g, card(hand[i]))
    assert.equal(g.strength(installed(g, id)), before + (count === 1 ? 3 : 2))
    assert.equal(g.runner.discard.length, count)
    assert.equal(g.runner.credits, 24)
    if (!count) assert.equal(installed(g, id).counters.virus, 0)
  })
}

test('Grappling Hook sacrifices itself to leave a particular row unbroken', () => {
  const g = choose(table(['grappling_hook'], { ice: ['endless_eula'] }), hq, a => a.label.includes('#4'))
  assert.deepEqual(g.run?.subs.map(s => !!s.broken), [true, true, true, false, true, true])
  assert.deepEqual(ids(g.runner.discard), ['grappling_hook'])
})

test('Lobisomem spends one power and one credit per selected barrier row', () => {
  const g = move(table([counters('lobisomem', 'power', 1)], { ice: ['endless_eula'] }), hq)
  const a = actions(g).find(a => a.breakCount === 2)!
  move(g, a, { breakPlan: { ice: a.breakQuote!.ice, subs: [0, 2] } })
  assert.equal(g.runner.credits, 22)
  assert.equal(installed(g, 'lobisomem').counters.power, 0)
  assert.deepEqual(g.run?.subs.map(s => !!s.broken), [true, false, true, false, false, false])
})
